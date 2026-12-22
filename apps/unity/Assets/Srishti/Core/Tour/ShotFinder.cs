using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using Srishti.Core.Figures;
using Srishti.Core.Hud;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;

namespace Srishti.Core.Tour
{
    /// <summary>The world as a tour sees it.</summary>
    public sealed class TourScene
    {
        public TerrainGrid Grid;
        public HeightField Heights;
        public FlightFloor Floor;
        public WorldStore Store;
        public MoverTracks Tracks;
        /// <summary>The part of the map, in tiles, in which the host tells of movement; elsewhere people are drawn where they were last seen. Null for all of it.</summary>
        public ViewArea? Known;
    }

    /// <summary>
    /// Chooses what to film next and how. It draws places by chance from villages, people, animals, water,
    /// woods and mountains, prefers what has not been shown lately and is not far, and of the best takes the
    /// shot with the clearest view and the kindest light.
    /// </summary>
    public sealed class ShotFinder
    {
        /// <summary>Faster than this many world minutes a second people are a blur that no camera can follow.</summary>
        const double FollowsUpTo = 2;
        /// <summary>Stops remembered, and how near another one counts as the same area.</summary>
        const int Remembered = 30;
        /// <summary>As many stops pass before the same mountain, lake or wood is shown again, and before the same kind of thing in one area is.</summary>
        const int LandAgain = 25, KindAgain = 10;
        const float SameArea = 260;
        /// <summary>Distance at which a place is half as welcome as one close by.</summary>
        const float HalfAsGoodAt = 900;
        /// <summary>Beyond the edge of the map there is only distant scenery: metres of map wanted behind a place, and the least share of them behind a mountain or lake.</summary>
        const float WithinMap = 700, LeastMapBehind = 0.6f;
        /// <summary>Places looked at closely for each stop, and ways to film each.</summary>
        const int Looked = 9, Bearings = 8;
        /// <summary>Kept clear of the map's edge, beyond which there is only scenery.</summary>
        const float EdgeMetres = 60, StreamEdgeMetres = 20;
        /// <summary>A shot of someone must show them at least this clearly.</summary>
        const float LeastForFollow = 0.5f;
        /// <summary>Metres that the ground rises for each across, from which it is steep; and by which a mountain is above the camera for each that it is away.</summary>
        const float Steep = 0.45f, MountainAbove = 0.12f;
        /// <summary>Tiles a second up to which someone counts as staying where they are, and metres around in which another is found in their stead.</summary>
        const float Still = 0.03f, Instead = 120;

        /// <summary>Something that has just happened, worth going to.</summary>
        sealed class News
        {
            public long Subject;
            public string Text;
            public double Until;
        }

        sealed class Stop
        {
            public StopKind About;
            public long? Subject;
            public Vector3 Place;
            public float Weight;
            public float Radius;
            /// <summary>It goes there for what has just happened, whatever it has shown before.</summary>
            public bool IsNews;
            public string Title, Detail = "";
        }

        readonly TourScene _scene;
        readonly Random _dice;
        readonly List<Shot> _past = new();
        readonly List<News> _news = new();
        readonly List<int> _peaks = new(), _woods = new(), _lakes = new();
        /// <summary>Rivers and streams: the tiles along each from its upper end to its lower.</summary>
        readonly List<List<int>> _streams = new();

        public ShotFinder(TourScene scene, int chance)
        {
            _scene = scene;
            _dice = new Random(chance);
            Explore();
        }

        /// <summary>Remembers what of the land is worth showing.</summary>
        void Explore()
        {
            var grid = _scene.Grid;
            Waters();
            const int look = 4;
            for (var y = look; y < grid.Height - look; y++)
                for (var x = look; x < grid.Width - look; x++)
                {
                    var i = y * grid.Width + x;
                    switch (grid.Tiles[i])
                    {
                        case TerrainKind.Mountain when IsPeak(i, 2): _peaks.Add(i); break;
                        case TerrainKind.Forest when Alike(i, 3): _woods.Add(i); break;
                        case TerrainKind.Water when Alike(i, 2): _lakes.Add(i); break;
                    }
                }
        }

        /// <summary>Finds every water that is long and narrow, and the way along it.</summary>
        void Waters()
        {
            const int shortest = 18, widest = 7;
            var grid = _scene.Grid;
            var seen = new bool[grid.Tiles.Length];
            var before = new Dictionary<int, int>();
            for (var i = 0; i < seen.Length; i++)
            {
                if (grid.Tiles[i] != TerrainKind.Water || seen[i]) continue;
                // The tile farthest from any is one end, and the farthest from that the other.
                var end = Farthest(i);
                foreach (var tile in before.Keys) seen[tile] = true;
                var other = Farthest(end);
                var way = new List<int> { other };
                while (way[^1] != end) way.Add(before[way[^1]]);
                if (way.Count < shortest || before.Count > way.Count * widest) continue;
                if (Level(way[0]) < Level(way[^1])) way.Reverse();
                _streams.Add(way);
            }

            float Level(int i) => _scene.Heights.Water.At(i % grid.Width, i / grid.Width);

            int Farthest(int from)
            {
                before.Clear();
                before[from] = from;
                var reached = new Queue<int>();
                reached.Enqueue(from);
                var last = from;
                while (reached.Count > 0)
                {
                    last = reached.Dequeue();
                    int x = last % grid.Width, y = last / grid.Width;
                    for (var ny = Math.Max(y - 1, 0); ny <= Math.Min(y + 1, grid.Height - 1); ny++)
                        for (var nx = Math.Max(x - 1, 0); nx <= Math.Min(x + 1, grid.Width - 1); nx++)
                        {
                            var next = ny * grid.Width + nx;
                            if (grid.Tiles[next] == TerrainKind.Water && before.TryAdd(next, last)) reached.Enqueue(next);
                        }
                }
                return last;
            }
        }

        bool IsPeak(int i, int reach)
        {
            var grid = _scene.Grid;
            for (var dy = -reach; dy <= reach; dy++)
                for (var dx = -reach; dx <= reach; dx++)
                    if (grid.Elevation[i + dy * grid.Width + dx] > grid.Elevation[i]) return false;
            return true;
        }

        /// <summary>The same kind of land all around.</summary>
        bool Alike(int i, int reach)
        {
            var grid = _scene.Grid;
            var kind = grid.Tiles[i];
            return grid.Tiles[i - reach] == kind && grid.Tiles[i + reach] == kind && grid.Tiles[i - reach * grid.Width] == kind && grid.Tiles[i + reach * grid.Width] == kind;
        }

        /// <summary>Puts something that happened on the list of what to show next.</summary>
        public void Tell(long subject, string text, double now, double forSeconds = 75)
        {
            _news.Add(new News { Subject = subject, Text = text, Until = now + forSeconds });
            if (_news.Count > 8) _news.RemoveAt(0);
        }

        /// <summary>The next shot, for a drone that is here and looks this way. Never null: there is always the land.</summary>
        public Shot Next(Vector3 eye, float yaw, double now)
        {
            _news.RemoveAll(n => n.Until < now);
            var stops = Stops().Select(s => (Stop: s, Worth: s.Weight * Fresh(s) * Near(s.Place, eye, s.About is StopKind.Person or StopKind.Animal) * (0.55f + 0.9f * Chance())))
                .OrderByDescending(s => s.Worth).Take(Looked).ToList();
            Shot best = null;
            float most = 0;
            foreach (var (stop, worth) in stops)
            {
                var (shot, quality) = Film(stop, eye, yaw);
                if (shot == null || quality * worth <= most) continue;
                (best, most) = (shot, quality * worth);
            }
            best ??= Vista(LandAt(_scene.Floor.Width / 2, _scene.Floor.Depth / 2, 1), yaw).Shot;
            _past.Add(best);
            if (_past.Count > Remembered) _past.RemoveAt(0);
            if (best.Subject is { } shown) _news.RemoveAll(n => n.Subject == shown);
            return best;
        }

        List<Stop> Stops()
        {
            var stops = new List<Stop>();
            var status = _scene.Store.Status;
            foreach (var s in status.Population.Settlements)
                stops.Add(new Stop
                {
                    About = StopKind.Settlement, Subject = s.Id, Place = On(s.X, s.Y, 3), Weight = 4, Radius = TileSpace.ToMetres(s.Radius),
                    Title = string.IsNullOrEmpty(s.Name) ? "A settlement" : s.Name,
                    Detail = $"{Wording.Count(s.Residents, "person", "people")} · {Wording.Count(s.Structures, "building")}",
                });
            var movers = _scene.Tracks.Ids;
            if (CanFollow(status))
            {
                for (var i = 0; i < 48 && movers.Count > 0; i++)
                    if (Mover(movers[_dice.Next(movers.Count)]) is { } stop) stops.Add(stop);
            }
            foreach (var news in _news)
            {
                if (!_scene.Store.Entities.TryGetValue(news.Subject, out var entity)) continue;
                var stop = entity.IsMover ? CanFollow(status) ? Mover(entity.Id, true) : null
                    : new Stop { About = StopKind.Building, Place = On(entity.X, entity.Y, 1.5f), Radius = 7, Subject = entity.Id };
                if (stop == null) continue;
                (stop.Weight, stop.Title, stop.IsNews) = (12, news.Text, true);
                if (!entity.IsMover) stop.Detail = "";
                stops.Add(stop);
            }
            Buildings(stops);
            for (var i = 0; i < 4 && _streams.Count > 0; i++)
            {
                var stream = _streams[_dice.Next(_streams.Count)];
                var tile = stream[_dice.Next(stream.Count)];
                stops.Add(new Stop { About = StopKind.River, Place = On(tile % _scene.Grid.Width + 0.5f, tile / _scene.Grid.Width + 0.5f, 0), Weight = 2.4f, Title = "The river" });
            }
            Land(_lakes, 2, StopKind.Lake, 1.2f, 60, "The lake");
            Land(_peaks, 3, StopKind.Mountain, 1.3f, 110, "The mountains");
            Land(_woods, 2, StopKind.Woods, 1.2f, 0, "The woods");
            for (var i = 0; i < 2; i++) stops.Add(LandAt(Between(EdgeMetres, _scene.Floor.Width - EdgeMetres), Between(EdgeMetres, _scene.Floor.Depth - EdgeMetres), IsLow(Light()) ? 1.5f : 0.9f));
            return stops;

            void Land(List<int> from, int count, StopKind about, float weight, float radius, string title)
            {
                for (var i = 0; i < count && from.Count > 0; i++)
                {
                    var tile = from[_dice.Next(from.Count)];
                    stops.Add(new Stop { About = about, Place = On(tile % _scene.Grid.Width + 0.5f, tile / _scene.Grid.Width + 0.5f, 0), Weight = weight, Radius = radius, Title = title });
                }
            }
        }

        /// <summary>A few finished buildings, each for itself.</summary>
        void Buildings(List<Stop> stops)
        {
            var all = _scene.Store.Entities.Values.Where(e => e.Record.Body is StructureBody { Complete: true } b && b.Kind is not ("palisade" or "store_pit")).ToList();
            for (var i = 0; i < 3 && all.Count > 0; i++)
            {
                var entity = all[_dice.Next(all.Count)];
                stops.Add(new Stop
                {
                    About = StopKind.Building, Subject = entity.Id, Place = On(entity.X, entity.Y, 1.5f), Weight = 1.8f, Radius = 7,
                    Title = HudText.Capital(Wording.Recipe(((StructureBody)entity.Record.Body).Kind)), Detail = Of(entity.X, entity.Y),
                });
            }

            string Of(float x, float y)
            {
                foreach (var s in _scene.Store.Status.Population.Settlements)
                    if ((s.X - x) * (s.X - x) + (s.Y - y) * (s.Y - y) < (s.Radius + 3) * (s.Radius + 3) && !string.IsNullOrEmpty(s.Name)) return s.Name;
                return "";
            }
        }

        public static bool CanFollow(WorldStatus status) =>
            status.Paused || !status.MaxSpeed && status.BaseTicksPerSecond * status.Speed * 1440 / Math.Max(1, status.TicksPerDay) <= FollowsUpTo;

        /// <summary>Someone to follow, or null for those who are asleep.</summary>
        Stop Mover(long id, bool isNews = false)
        {
            var entity = _scene.Store.Entities[id];
            if (entity.Activity == ActivityKind.Sleep && !isNews || !_scene.Tracks.TryPosition(id, out var at)) return null;
            var isKnown = !(_scene.Known is { } known) || at.X >= known.X0 && at.Y >= known.Y0 && at.X <= known.X1 && at.Y <= known.Y1;
            // Those on their way are soon behind a tree. Somebody is found there when the drone arrives.
            if (!isNews && !IsStill(id)) return null;
            var isBusy = entity.Activity is not (ActivityKind.Idle or ActivityKind.Unknown or ActivityKind.Sleep);
            var isPerson = entity.Record.Body is HumanBody;
            // Too small to make out from the air.
            if (entity.Record.Body is AnimalBody { Species: Species.Rabbit }) return null;
            var weight = isPerson ? isBusy ? 7 : 4 : 3.5f;
            // On a steep slope the camera looks down at the ground, and whoever stands there seems to hang in the air.
            float d = TileSpace.ToTiles(2), east = _scene.Heights.At(at.X + d, at.Y) - _scene.Heights.At(at.X - d, at.Y), north = _scene.Heights.At(at.X, at.Y + d) - _scene.Heights.At(at.X, at.Y - d);
            if (MathF.Sqrt(east * east + north * north) / 4 > Steep) weight *= 0.3f;
            // Of those out of sight the host has not told lately.
            if (!isKnown) weight *= 0.5f;
            // Those in company make the better picture.
            var company = 0;
            foreach (var other in _scene.Store.Entities.Values)
                if (other.IsMover && other.Id != id && Math.Abs(other.X - at.X) < 1.5f && Math.Abs(other.Y - at.Y) < 1.5f) company++;
            weight *= 1 + 0.25f * Math.Min(company, 4);
            return new Stop
            {
                About = isPerson ? StopKind.Person : StopKind.Animal, Subject = id, Place = On(at.X, at.Y, 1),
                Weight = weight,
                Title = entity.Record.Body is AnimalBody animal ? HudText.Capital(HudText.Words(animal.Species)) : _scene.Store.Describe(id),
                Detail = Doing(entity.Activity),
            };
        }

        bool IsStill(long id)
        {
            var entity = _scene.Store.Entities[id];
            if (entity.Target != null || TimeLapse.Runs(entity.Activity)) return false;
            var (x, y) = _scene.Tracks.Velocity(id);
            return x * x + y * y < Still * Still;
        }

        /// <summary>
        /// Looks again at a shot of someone when the drone is nearly there, for they may have moved on: the best
        /// way to film them as they are now, or else somebody near. Null if there is nobody to be seen.
        /// </summary>
        public Shot Again(Shot shot, Vector3 eye, bool isNews)
        {
            if (!CanFollow(_scene.Store.Status) || shot.Subject is not { } id) return null;
            Shot best = null;
            float most = 0;
            foreach (var entity in _scene.Store.Entities.Values)
            {
                var isSame = entity.Id == id;
                if (!entity.IsMover || !isSame && (isNews || Flat(On(entity.X, entity.Y, 0), shot.Place) > Instead)) continue;
                if (Mover(entity.Id, isNews) is not { } stop) continue;
                var (found, quality) = Film(stop, eye, 0);
                // It stays with the one it came for unless another is much better to see.
                quality *= stop.Weight * (isSame ? 2 : 1);
                if (found == null || quality <= most) continue;
                (best, most) = (found, quality);
            }
            if (best == null) return null;
            if (isNews) (best.Title, best.Detail) = (shot.Title, shot.Detail);
            best.IsNews = isNews;
            if (_past.Count > 0) _past[^1] = best;
            return best;
        }

        /// <summary>What someone is seen doing, for a caption.</summary>
        public static string Doing(ActivityKind activity) => activity switch
        {
            ActivityKind.Unknown or ActivityKind.Idle => "",
            ActivityKind.Wander => "Out walking",
            ActivityKind.Drink => "Drinking",
            ActivityKind.Forage => "Foraging",
            ActivityKind.Eat => "Eating",
            ActivityKind.Sleep => "Asleep",
            ActivityKind.Flee => "Running for safety",
            ActivityKind.Socialise => "Among friends",
            ActivityKind.Hunt => "Hunting",
            ActivityKind.Feed or ActivityKind.Care => "Caring for another",
            ActivityKind.Court => "Courting",
            ActivityKind.Follow => "Following",
            ActivityKind.Graze => "Grazing",
            ActivityKind.Gather => "Gathering",
            ActivityKind.Craft => "Making something",
            ActivityKind.Build => "Building",
            ActivityKind.Store => "Filling the stores",
            ActivityKind.Fetch => "Fetching",
            ActivityKind.Tend => "Tending the field",
            ActivityKind.Harvest => "Harvesting",
            ActivityKind.Tame => "Taming an animal",
            ActivityKind.Salvage => "Salvaging",
            ActivityKind.Ritual => "At a rite",
            ActivityKind.Defend => "Defending",
            ActivityKind.Experiment => "Trying something new",
            ActivityKind.Record => "Keeping records",
            ActivityKind.Study => "Studying",
            _ => HudText.Capital(HudText.Words(activity)),
        };

        Stop LandAt(float x, float z, float weight)
        {
            var status = _scene.Store.Status;
            return new Stop
            {
                About = StopKind.Land, Place = new Vector3(x, _scene.Floor.SurfaceAt(x, z), z), Weight = weight,
                Title = string.IsNullOrEmpty(status.Name) ? "The valley" : status.Name,
                Detail = (status.Season == Season.Unknown ? "" : $"{status.Season}, ") + $"year {status.Year + 1}",
            };
        }

        /// <summary>Less for what has just been shown, for the same kind of stop, and for the same area.</summary>
        float Fresh(Stop stop)
        {
            if (stop.IsNews) return 1;
            float fresh = 1;
            for (var i = 0; i < _past.Count; i++)
            {
                var ago = _past.Count - i;
                var past = _past[i];
                if (past.About == stop.About) fresh *= ago == 1 ? 0.12f : ago == 2 ? 0.5f : ago == 3 ? 0.8f : 1;
                if (stop.Subject != null && past.Subject == stop.Subject && past.About == stop.About) fresh *= Math.Min(1, ago / 16f);
                else if (Flat(past.Place, stop.Place) < SameArea) fresh *= past.About != stop.About ? 1 - 0.5f / ago
                    : ago <= LandAgain && stop.About is StopKind.Mountain or StopKind.Lake or StopKind.Woods ? 0.02f
                    : ago <= KindAgain ? 0.15f : 1 - 0.5f / ago;
            }
            return fresh;
        }

        /// <summary>Someone far off has often left by the time the drone is there.</summary>
        static float Near(Vector3 place, Vector3 eye, bool mayLeave) => 1 / (1 + Flat(place, eye) / (mayLeave ? HalfAsGoodAt / 3 : HalfAsGoodAt));

        /// <summary>The best way to show a place, and how good it is; about 1 for a clear view in fair light.</summary>
        (Shot Shot, float Quality) Film(Stop stop, Vector3 eye, float yaw)
        {
            switch (stop.About)
            {
                case StopKind.River: return Course(stop, RiverCourse(stop.Place), 7, 45, 9, ShotKind.River);
                case StopKind.Woods: return Course(stop, WoodsCourse(stop.Place), 26, 90, 12, ShotKind.Woods);
                case StopKind.Land: return Vista(stop, yaw);
            }
            Shot best = null;
            float most = 0;
            var kind = Kind(stop);
            // From where it comes, or not far beside that, so that the place is ahead on the way there.
            var here = Bearing(stop.Place, eye);
            var side = Chance() < 0.5f ? -1 : 1;
            for (var i = 0; i < Bearings; i++)
            {
                var off = 360f / Bearings * i;
                var shot = Around(stop, kind, here + off * side, side);
                if (stop.About is StopKind.Mountain or StopKind.Lake && MapBehind(shot) < LeastMapBehind) continue;
                var turned = Math.Abs((float)Math.IEEERemainder(off, 360));
                var seen = Quality(shot);
                var quality = seen * (1 - turned / 360);
                if (kind == ShotKind.Follow && seen < LeastForFollow || best != null && quality <= most) continue;
                (best, most) = (shot, quality);
            }
            return (best, most);
        }

        ShotKind Kind(Stop stop)
        {
            if (stop.About is StopKind.Person or StopKind.Animal) return ShotKind.Follow;
            var last = _past.Count > 0 ? _past[^1].Kind : ShotKind.Vista;
            ShotKind kind;
            // Houses are soon small when the drone rises from them, and from over a mountain it sees past the edge of the map.
            do kind = (ShotKind)_dice.Next(stop.About == StopKind.Lake ? 3 : 2);
            while (kind == last);
            return kind;
        }

        Shot Around(Stop stop, ShotKind kind, float bearing, int side)
        {
            var shot = Of(stop, kind);
            var place = shot.Place;
            var size = Math.Clamp(stop.Radius, 7, 130);
            var isHouse = stop.About == StopKind.Building;
            switch (kind)
            {
                case ShotKind.Follow:
                    var isSmall = stop.About == StopKind.Animal;
                    shot.Seconds = 26;
                    shot.Pose = Moves.Orbit(place, bearing, isSmall ? 9 : 11, isSmall ? 2.2f : 3, 2.2f * side);
                    break;
                case ShotKind.Orbit:
                    var away = 16 + size * 1.5f;
                    shot.Seconds = 30;
                    // As fast over the ground around a hut as around a mountain.
                    shot.Pose = Moves.Orbit(place, bearing, away, 3 + away * 0.38f, Math.Clamp(7 / away * 180 / MathF.PI, 1.5f, 4.5f) * side);
                    break;
                case ShotKind.Approach:
                    shot.Seconds = 26;
                    shot.Pose = Moves.Glide(place, bearing, 24 * side, isHouse ? (55, 18) : (120 + size * 2, 40 + size * 0.8f), isHouse ? (15, 5) : (11 + size * 0.8f, 4 + size * 0.3f), shot.Seconds);
                    break;
                default:
                    shot.Seconds = 26;
                    shot.Pose = Moves.Glide(place, bearing, 30 * side, (12 + size * 0.85f, 4 + size * 0.2f), (100 + size * 1.9f, 55 + size * 0.8f), shot.Seconds);
                    break;
            }
            if (stop.About == StopKind.Mountain)
            {
                // From below, so that it stands against the sky.
                var level = shot.Pose;
                shot.Pose = t =>
                {
                    var eye = level(t).Eye;
                    eye.Y = place.Y - MountainAbove * Flat(eye, place);
                    return new CameraPose(eye, place);
                };
            }
            return shot;
        }

        static Shot Of(Stop stop, ShotKind kind) => new() { Kind = kind, About = stop.About, Subject = stop.Subject, Place = stop.Place, Title = stop.Title, Detail = stop.Detail, IsNews = stop.IsNews };

        (Shot, float) Course(Stop stop, List<Vector3> course, float up, float ahead, float speed, ShotKind kind)
        {
            if (course.Count < 2) return (null, 0);
            float length = 0;
            for (var i = 1; i < course.Count; i++) length += Vector3.Distance(course[i], course[i - 1]);
            var seconds = (length - ahead) / speed;
            if (seconds < 14) return (null, 0);
            var shot = Of(stop, kind);
            shot.Place = course[course.Count / 2];
            shot.Seconds = Math.Min(seconds, 32);
            shot.Pose = Moves.Along(course, up, ahead, speed);
            // It flies over the trees rather than looking through them.
            return (shot, Math.Min(1, 0.45f + 0.55f * Quality(shot)));
        }

        /// <summary>Down the river, or a stream, for some 400 m, with its bends evened out.</summary>
        List<Vector3> RiverCourse(Vector3 from)
        {
            const int longest = 44;
            var course = new List<Vector3>();
            var tile = (int)TileSpace.ToTiles(from.Z) * _scene.Grid.Width + (int)TileSpace.ToTiles(from.X);
            var stream = _streams.Find(s => s.Contains(tile));
            if (stream == null) return course;
            // Not beyond its end, which would leave a short course.
            var start = Math.Clamp(stream.IndexOf(tile), 0, Math.Max(0, stream.Count - longest));
            for (var i = start; i < Math.Min(start + longest, stream.Count); i++)
            {
                var at = On(stream[i] % _scene.Grid.Width + 0.5f, stream[i] / _scene.Grid.Width + 0.5f, 0);
                if (Inside(at.X, at.Z, StreamEdgeMetres)) course.Add(at);
                else if (course.Count > 0) break;
            }
            for (var pass = 0; pass < 10; pass++)
                for (var i = 1; i < course.Count - 1; i++) course[i] = (course[i - 1] + course[i] * 2 + course[i + 1]) / 4;
            return course;
        }

        /// <summary>Straight over the woods, the way they reach farthest, and no farther than they do.</summary>
        List<Vector3> WoodsCourse(Vector3 middle)
        {
            const float step = 20, farthest = 240;
            float best = 0, along = 0, first = 0, last = 0;
            for (var i = 0; i < 12; i++)
            {
                var way = i * 30f;
                float back = Reaches(way + 180), ahead = Reaches(way);
                var worth = (back + ahead) * (0.7f + 0.3f * Kindness(way));
                if (worth > best) (best, along, first, last) = (worth, way, -back, ahead);
            }
            var course = new List<Vector3>();
            for (var far = first; far <= last; far += step)
            {
                var at = middle + Moves.Out(along, far);
                course.Add(new Vector3(at.X, _scene.Floor.SurfaceAt(at.X, at.Z), at.Z));
            }
            for (var pass = 0; pass < 6; pass++)
                for (var i = 1; i < course.Count - 1; i++) course[i] = (course[i - 1] + course[i] * 2 + course[i + 1]) / 4;
            return course;

            float Reaches(float way)
            {
                var far = step;
                while (far <= farthest)
                {
                    var at = middle + Moves.Out(way, far);
                    if (!Inside(at) || _scene.Grid.TileAt((int)TileSpace.ToTiles(at.X), (int)TileSpace.ToTiles(at.Z)) != TerrainKind.Forest) break;
                    far += step;
                }
                return far - step;
            }
        }

        /// <summary>Across the land from high above it: into a low sun, or the moon, and with a high one from the side.</summary>
        (Shot Shot, float Quality) Vista(Stop stop, float yaw)
        {
            var shot = Of(stop, ShotKind.Vista);
            shot.Seconds = 28;
            var eye = stop.Place + Vector3.UnitY * 60;
            eye.Y = Math.Max(eye.Y, _scene.Floor.At(eye.X, eye.Z) + 8);
            var side = Chance() < 0.5f ? -1 : 1;
            Shot best = null;
            float most = -1;
            var light = Light();
            for (var i = 0; i < 12; i++)
            {
                var way = i * 30f;
                // How far it sees over the map that way, and a skyline of mountains.
                float seen = 0, high = 0;
                for (var far = 120f; far <= 1500; far += 120)
                {
                    var at = eye + Moves.Out(way, far);
                    if (!Inside(at)) break;
                    var top = _scene.Floor.SurfaceAt(at.X, at.Z);
                    if (top > eye.Y + far * 0.12f) break;
                    seen++;
                    if (top > eye.Y) high = 1;
                }
                var quality = 0.35f + 0.4f * Math.Min(1, seen / 8) + 0.15f * high;
                var towards = Towards(light, way);
                quality += IsLow(light) ? 0.45f * Math.Max(0, towards) : 0.2f * Kindness(way);
                quality *= 1 - 0.25f * Math.Abs((float)Math.IEEERemainder(way - yaw, 360)) / 180;
                if (quality <= most) continue;
                most = quality;
                best = shot;
                shot.Pose = Moves.Pan(eye, way, IsLow(light) ? 3 : 7, 46 * side, 2.2f * side, shot.Seconds);
            }
            return (best, most);
        }

        /// <summary>How good a shot is: what it is about in clear view all along, in fair light, over the map and as low as it wants to be.</summary>
        public float Quality(Shot shot)
        {
            const int looks = 5;
            float sum = 0;
            for (var i = 0; i < looks; i++)
            {
                var pose = shot.Pose(shot.Seconds * i / (looks - 1));
                var eye = pose.Eye;
                if (!Inside(eye.X, eye.Z)) continue;
                var floor = _scene.Floor.LowAt(eye.X, eye.Z);
                var lifted = Math.Max(0, floor - eye.Y);
                eye.Y = Math.Max(eye.Y, floor);
                var away = Vector3.Distance(eye, pose.LookAt);
                var clear = _scene.Floor.Sight(eye, pose.LookAt);
                var ahead = Bearing(eye, pose.LookAt);
                sum += (shot.Kind == ShotKind.Follow ? 1 : 0.15f + 0.85f * MapAhead(eye, ahead)) * clear * (1 - 0.7f * Math.Min(1, lifted / Math.Max(6, away * 0.6f))) * (0.65f + 0.35f * Kindness(ahead));
            }
            return sum / looks;
        }

        /// <summary>The share of <see cref="WithinMap"/> that lies on the map this way.</summary>
        float MapAhead(Vector3 eye, float bearing)
        {
            const float step = 50;
            float far = step;
            while (far < WithinMap && Inside(eye + Moves.Out(bearing, far))) far += step;
            return far / WithinMap;
        }

        /// <summary>The least of it at the start, in the middle and at the end of a shot.</summary>
        float MapBehind(Shot shot)
        {
            float least = 1;
            for (var i = 0; i < 3; i++)
            {
                var pose = shot.Pose(shot.Seconds * i / 2);
                least = Math.Min(least, MapAhead(pose.Eye, Bearing(pose.Eye, pose.LookAt)));
            }
            return least;
        }

        /// <summary>From 0, looking into a high sun, to 1 with the light from the side or behind.</summary>
        float Kindness(float yaw)
        {
            var light = Light();
            return 1 - HeightField.Smooth((Towards(light, yaw) - 0.2f) / 0.8f) * Math.Clamp(1.2f - light.Y, 0, 1);
        }

        static float Towards(Vector3 light, float yaw)
        {
            var flat = MathF.Sqrt(light.X * light.X + light.Z * light.Z);
            return flat < 0.05f ? 0 : Vector3.Dot(light, Moves.Out(yaw, 1)) / flat;
        }

        /// <summary>Near the horizon, when it colours the sky.</summary>
        static bool IsLow(Vector3 light) => light.Y < 0.3f;

        /// <summary>To the sun, or to the moon at night.</summary>
        Vector3 Light()
        {
            var minutes = _scene.Store.Tick * 1440.0 / Math.Max(1, _scene.Store.Status.TicksPerDay);
            double minute = minutes % 1440, day = minutes / 1440 % 365;
            var sun = SunPath.SunDirection(minute, day);
            return sun.Y > 0 ? sun : SunPath.MoonDirection(minute, day);
        }

        bool Inside(Vector3 at) => Inside(at.X, at.Z);

        bool Inside(float x, float z, float edge = EdgeMetres)
        {
            edge = Math.Min(edge, Math.Min(_scene.Floor.Width, _scene.Floor.Depth) / 8);
            return x >= edge && z >= edge && x <= _scene.Floor.Width - edge && z <= _scene.Floor.Depth - edge;
        }

        /// <summary>A place in tiles, some metres over the ground.</summary>
        Vector3 On(float x, float y, float over) => new(TileSpace.ToMetres(x), _scene.Heights.SurfaceAt(x, y) + over, TileSpace.ToMetres(y));

        float Chance() => (float)_dice.NextDouble();
        float Between(float least, float most) => least + (most - least) * Chance();
        static float Bearing(Vector3 from, Vector3 to) => MathF.Atan2(to.X - from.X, to.Z - from.Z) * 180 / MathF.PI;
        static float Flat(Vector3 a, Vector3 b) => MathF.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Z - b.Z) * (a.Z - b.Z));
    }
}
