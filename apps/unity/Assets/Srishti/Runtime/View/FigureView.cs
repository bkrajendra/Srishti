using System;
using System.Collections.Generic;
using Srishti.Core.Figures;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.World;
using Srishti.Runtime.World;
using UnityEngine;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Shows the people and animals near the camera as moving models, each with its own size and colours.
    /// Those too far away to make out are left to <see cref="EntityMarkers"/>.
    /// </summary>
    [DefaultExecutionOrder(50)]
    public sealed class FigureView : MonoBehaviour
    {
        /// <summary>Most figures at once; the nearest ones are shown.</summary>
        const int MostMedium = 160, MostHigh = 260;
        /// <summary>Figures outside the picture are kept this near, for their shadows, in metres.</summary>
        const float Beside = 25;
        const float FadeSeconds = 0.25f, GaitFadeSeconds = 0.4f;
        /// <summary>How quickly legs take up another pace.</summary>
        const float PaceSeconds = 0.25f;
        const float TiltSeconds = 0.3f;
        /// <summary>Turns a haft that stands in the left hand to the right, over the lap.</summary>
        static readonly Quaternion Across = Quaternion.Euler(0, 78, 0);
        static readonly string[] Places = { "thing_r", "thing_l", "thing_head" };
        /// <summary>Between two frames from the host someone who walks on may wait a moment; legs keep going.</summary>
        const float WaitSeconds = 0.2f;
        const float DegreesPerSecond = 540, ClimbPerSecond = 6;
        /// <summary>Share of its height that a swimmer is under water.</summary>
        const float Swims = 0.62f;
        const double DaysPerYear = 365;
        /// <summary>Bedding on the floor of a shelter, in metres.</summary>
        const float BedLift = 0.12f;

        static readonly int PartsId = Shader.PropertyToID("_Parts");

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] PropView props;
        [SerializeField] Camera view;
        [SerializeField] GameObject deer, boar, wolf, rabbit;
        [Tooltip("One for each of Outfits.Prefabs, by name.")]
        [SerializeField] GameObject[] people;
        [Tooltip("Props.fbx: a mesh for each Prop, by name.")]
        [SerializeField] GameObject things;
        [SerializeField] Material thingLook;

        sealed class Shown
        {
            public GameObject Prefab;
            public Transform Place;
            public Animator Animator;
            public SkinnedMeshRenderer[] Skins;
            /// <summary>In the right hand, the left hand and on the head; empty for animals.</summary>
            public Thing[] Things;
            public long Id;
            /// <summary>Counts up with every frame in which it is wanted.</summary>
            public int Seen;
            public string Clip;
            /// <summary>Upright, or as the ground lies under those that lie down or go on four legs.</summary>
            public Vector3 Up;
            public float Size, Height, Yaw, Feet, Speed, Waited, Rate;
        }

        sealed class Thing
        {
            public Prop Is;
            public MeshFilter Shape;
            public MeshRenderer Skin;
        }

        readonly Dictionary<long, Shown> _shown = new();
        readonly Mesh[] _meshes = new Mesh[Enum.GetValues(typeof(Prop)).Length];
        MaterialPropertyBlock _plain;
        readonly Dictionary<GameObject, Stack<Shown>> _spare = new();
        readonly List<(float Away, long Id)> _wanted = new();
        readonly List<long> _gone = new();
        readonly Dictionary<string, int> _states = new();
        /// <summary>The looks of men and women in the clothes of now.</summary>
        GameObject[] _men, _women;
        readonly Plane[] _sides = new Plane[6];
        readonly Vector4[] _parts = new Vector4[FigureLook.Parts];
        MaterialPropertyBlock _look;
        int _frame;

        /// <summary>Whether this person or animal is shown as a model now.</summary>
        public bool Shows(long id) => _shown.ContainsKey(id);

        public int Count => _shown.Count;
        /// <summary>The land on which those who can be made out were last shown.</summary>
        public HeightField ShownOn { get; private set; }

        void Awake()
        {
            _look = new MaterialPropertyBlock();
            _men = Wearing(Outfits.StoneAge, Sex.Male);
            _women = Wearing(Outfits.StoneAge, Sex.Female);
            foreach (var shape in things.GetComponentsInChildren<MeshFilter>(true))
                if (Enum.TryParse<Prop>(shape.name, out var prop)) _meshes[(int)prop] = shape.sharedMesh;
            for (var i = 1; i < _meshes.Length; i++)
                if (_meshes[i] == null) throw new InvalidOperationException($"Props.fbx has no {(Prop)i}.");
            _plain = new MaterialPropertyBlock();
            Array.Fill(_parts, Vector4.one);
            _plain.SetVectorArray(PartsId, _parts);
            foreach (var clip in HumanClips.All) _states[clip] = Animator.StringToHash(clip);
            foreach (var clip in AnimalClips.All) _states[clip] = Animator.StringToHash(clip);
        }

        void Update()
        {
            if (!landscape.Ready || !client.Store.HasWorld) return;
            _frame++;
            Choose();
            foreach (var (away, id) in _wanted)
            {
                var entity = client.Store.Entities[id];
                if (!_shown.TryGetValue(id, out var figure) || figure.Prefab != ModelOf(entity))
                {
                    if (figure != null) Hide(figure);
                    figure = Show(entity);
                }
                figure.Seen = _frame;
                Move(figure, entity);
            }
            _gone.Clear();
            foreach (var figure in _shown.Values)
                if (figure.Seen != _frame) _gone.Add(figure.Id);
            foreach (var id in _gone) Hide(_shown[id]);
            ShownOn = landscape.Heights;
        }

        /// <summary>Finds who is near enough to be made out, nearest first when there are too many.</summary>
        void Choose()
        {
            _wanted.Clear();
            var eye = view.transform.position;
            GeometryUtility.CalculateFrustumPlanes(view, _sides);
            foreach (var id in client.Tracks.Ids)
            {
                if (client.Tracks.LiesIn(id) is { IsHidden: true }) continue;
                client.Tracks.TryPosition(id, out var p);
                var height = Figure.HeightOf(client.Store.Entities[id].Record.Body);
                // Without looking up the ground this is off by a hill's height at most, for those far off.
                float east = TileSpace.ToMetres(p.X) - eye.x, north = TileSpace.ToMetres(p.Y) - eye.z;
                var reach = EntityMarkers.TrueUpTo(height, view);
                if (east * east + north * north > reach * reach) continue;
                var feet = landscape.OnSurface(p.X, p.Y);
                var away = Vector3.Distance(eye, feet);
                if (away > reach || away > Beside && Outside(feet + Vector3.up * (height / 2), height + 1)) continue;
                _wanted.Add((away, id));
            }
            var most = QualitySettings.GetQualityLevel() > 0 ? MostHigh : MostMedium;
            if (_wanted.Count <= most) return;
            _wanted.Sort((a, b) => a.Away.CompareTo(b.Away));
            _wanted.RemoveRange(most, _wanted.Count - most);
        }

        bool Outside(Vector3 middle, float radius)
        {
            foreach (var side in _sides)
                if (side.GetDistanceToPoint(middle) < -radius) return true;
            return false;
        }

        GameObject[] Wearing(OutfitSet set, Sex sex)
        {
            var looks = new GameObject[set.Looks(sex)];
            for (var i = 0; i < looks.Length; i++)
            {
                var name = Outfits.Prefab(sex, set, i);
                looks[i] = Array.Find(people, p => p.name == name) ?? throw new InvalidOperationException($"There is no {name}. Run Srishti, Build figures.");
            }
            return looks;
        }

        GameObject ModelOf(WorldEntity entity)
        {
            if (entity.Record.Body is AnimalBody animal)
                return animal.Species switch { Species.Boar => boar, Species.Wolf => wolf, Species.Rabbit => rabbit, _ => deer };
            var sex = (entity.Record.Body as HumanBody)?.Sex ?? Sex.Unknown;
            return (sex == Sex.Female ? _women : _men)[Outfits.LookOf(entity.Id, sex, Outfits.StoneAge)];
        }

        Shown Show(WorldEntity entity)
        {
            var body = entity.Record.Body;
            var prefab = ModelOf(entity);
            if (!_spare.TryGetValue(prefab, out var spare)) _spare[prefab] = spare = new Stack<Shown>();
            if (!spare.TryPop(out var figure))
            {
                var made = Instantiate(prefab, transform);
                figure = new Shown { Prefab = prefab, Place = made.transform, Animator = made.GetComponentInChildren<Animator>(), Skins = made.GetComponentsInChildren<SkinnedMeshRenderer>(), Things = ThingsOf(made) };
            }

            var born = body switch { HumanBody h => h.BirthTick, AnimalBody a => a.BirthTick, _ => 0 };
            var years = (float)((client.Store.Tick - born) / (Math.Max(client.Store.Status.TicksPerDay, 1) * DaysPerYear));
            var look = body is AnimalBody beast ? FigureLook.OfAnimal(entity.Id, beast.Species, beast.Sex, years) : FigureLook.OfHuman(entity.Id, (body as HumanBody)?.Sex ?? Sex.Unknown, years);
            for (var i = 0; i < _parts.Length; i++) _parts[i] = new Vector4(look.Tints[i].X, look.Tints[i].Y, look.Tints[i].Z, 1);
            _look.SetVectorArray(PartsId, _parts);

            figure.Id = entity.Id;
            figure.Size = look.Size;
            figure.Height = Figure.HeightOf(body) * look.Size;
            figure.Place.localScale = Vector3.one * look.Size;
            figure.Clip = null;
            figure.Speed = 0;
            figure.Waited = WaitSeconds;
            // Until it walks somewhere it looks a way of its own.
            figure.Yaw = entity.Id * 137.5f % 360;
            figure.Feet = float.NaN;
            figure.Animator.enabled = true;
            foreach (var skin in figure.Skins)
            {
                skin.SetPropertyBlock(_look);
                skin.enabled = true;
            }
            return _shown[entity.Id] = figure;
        }

        Thing[] ThingsOf(GameObject figure)
        {
            var found = new List<Thing>();
            foreach (var name in Places)
                foreach (var place in figure.GetComponentsInChildren<Transform>())
                {
                    if (place.name != name) continue;
                    var thing = new Thing { Shape = place.gameObject.AddComponent<MeshFilter>(), Skin = place.gameObject.AddComponent<MeshRenderer>() };
                    thing.Skin.sharedMaterial = thingLook;
                    thing.Skin.lightProbeUsage = UnityEngine.Rendering.LightProbeUsage.Off;
                    thing.Skin.reflectionProbeUsage = UnityEngine.Rendering.ReflectionProbeUsage.Off;
                    thing.Skin.motionVectorGenerationMode = MotionVectorGenerationMode.Camera;
                    thing.Skin.SetPropertyBlock(_plain);
                    thing.Skin.enabled = false;
                    found.Add(thing);
                }
            return found.ToArray();
        }

        void Give(Thing thing, Prop prop)
        {
            if (thing.Is == prop) return;
            thing.Is = prop;
            thing.Shape.sharedMesh = _meshes[(int)prop];
            thing.Skin.enabled = prop != Prop.None;
        }

        void Hide(Shown figure)
        {
            _shown.Remove(figure.Id);
            // Switched off rather than inactive: waking an animator up again is slow.
            figure.Animator.enabled = false;
            foreach (var skin in figure.Skins) skin.enabled = false;
            foreach (var thing in figure.Things) Give(thing, Prop.None);
            _spare[figure.Prefab].Push(figure);
        }

        /// <summary>Away from the ground, as it lies this many metres around a place given in tiles.</summary>
        Vector3 GroundUp(float x, float y, float around)
        {
            var heights = landscape.Heights;
            var d = TileSpace.ToTiles(around);
            return new Vector3(heights.At(x - d, y) - heights.At(x + d, y), 2 * around, heights.At(x, y - d) - heights.At(x, y + d)).normalized;
        }

        void Move(Shown figure, WorldEntity entity)
        {
            client.Tracks.TryPosition(entity.Id, out var p);
            var at = landscape.OnSurface(p.X, p.Y);
            // Wades in shallow water, swims in deep.
            at.y = Mathf.Max(landscape.Heights.At(p.X, p.Y), at.y - figure.Height * Swims);
            var isLevel = at.y > landscape.Heights.At(p.X, p.Y) + 0.01f;
            if (props.FloorAt(at) is { } floor)
            {
                at.y = Mathf.Max(at.y, floor);
                isLevel = true;
            }
            var bed = client.Tracks.LiesIn(entity.Id);
            if (bed != null) at.y += BedLift;
            var isNew = float.IsNaN(figure.Feet);
            var up = isLevel || entity.Record.Body is HumanBody && figure.Clip != "sleeping" ? Vector3.up : GroundUp(p.X, p.Y, figure.Height / 2);
            figure.Up = isNew ? up : Vector3.Slerp(figure.Up, up, 1 - Mathf.Exp(-Time.deltaTime / TiltSeconds));
            // Steps up onto a floor and down from it; on open ground it keeps to the ground.
            var climb = ClimbPerSecond * Time.deltaTime + (isNew ? float.MaxValue : new Vector2(at.x - figure.Place.position.x, at.z - figure.Place.position.z).magnitude * 1.5f);
            figure.Feet = isNew ? at.y : Mathf.MoveTowards(figure.Feet, at.y, climb);
            at.y = figure.Feet;

            var (east, north) = client.Tracks.Velocity(entity.Id);
            var speed = TileSpace.ToMetres(Mathf.Sqrt(east * east + north * north)) / figure.Size;
            if (speed > HumanClips.Moving)
            {
                var yaw = Mathf.Atan2(east, north) * Mathf.Rad2Deg;
                figure.Yaw = isNew ? yaw : Mathf.MoveTowardsAngle(figure.Yaw, yaw, DegreesPerSecond * Time.deltaTime);
                figure.Speed = speed;
                figure.Waited = 0;
            }
            else if ((figure.Waited += Time.deltaTime) >= WaitSeconds) figure.Speed = 0;
            if (bed != null) figure.Yaw = isNew ? bed.Yaw : Mathf.MoveTowardsAngle(figure.Yaw, bed.Yaw, DegreesPerSecond * Time.deltaTime);
            figure.Place.SetPositionAndRotation(at, Quaternion.FromToRotation(Vector3.up, figure.Up) * Quaternion.Euler(0, figure.Yaw, 0));

            var person = entity.Record.Human;
            var choice = entity.Record.Body is AnimalBody animal
                ? AnimalClips.Of(animal.Species).Choose(entity.Activity, figure.Speed)
                : HumanClips.Choose(entity.Activity, figure.Speed, person?.Vitals?.Health < 0.4f, person?.Needs?.Fatigue > 0.8f, entity.Id, entity.Held, entity.Tool);
            if (figure.Things.Length > 0)
            {
                Give(figure.Things[0], choice.Right);
                Give(figure.Things[1], choice.Left);
                figure.Things[1].Shape.transform.localRotation = choice.Across ? Across : Quaternion.identity;
                Give(figure.Things[2], choice.Head);
            }
            // Legs speed up and slow down rather than jump to another pace.
            var isFirst = figure.Clip == null;
            figure.Rate = isFirst ? choice.Rate : Mathf.Lerp(figure.Rate, choice.Rate, 1 - Mathf.Exp(-Time.deltaTime / PaceSeconds));
            figure.Animator.speed = figure.Rate;
            if (choice.Clip == figure.Clip) return;
            var state = _states[choice.Clip];
            // Nobody moves in step with another.
            if (isFirst) figure.Animator.Play(state, 0, entity.Id * 0.618f % 1);
            else if (Array.IndexOf(HumanClips.Gaits, choice.Clip) >= 0 && Array.IndexOf(HumanClips.Gaits, figure.Clip) >= 0)
            {
                // From one gait to another the step goes on where it is.
                var now = figure.Animator.GetCurrentAnimatorStateInfo(0);
                figure.Animator.CrossFade(state, GaitFadeSeconds * figure.Rate / Mathf.Max(now.length, 0.1f), 0, now.normalizedTime % 1);
            }
            else figure.Animator.CrossFadeInFixedTime(state, FadeSeconds * figure.Rate, 0);
            figure.Clip = choice.Clip;
        }
    }
}
