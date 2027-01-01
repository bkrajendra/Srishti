using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Audio;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    /// <summary>The settings, playlist and gate cases follow apps/web/src/audio/settings.test.ts.</summary>
    public class AudioTests
    {
        static Dictionary<string, string> Store() => new();

        [Test]
        public void Levels_default_when_nothing_is_saved()
        {
            var levels = SoundLevels.Load(_ => null);
            foreach (var group in SoundLevels.Groups)
            {
                Assert.That(levels.Volume(group), Is.EqualTo(SoundLevels.Defaults[group]));
                Assert.That(levels.IsMuted(group), Is.False);
            }
            Assert.That(SoundLevels.Load(null).Volume(SoundGroup.Music), Is.EqualTo(SoundLevels.Defaults[SoundGroup.Music]));
        }

        [Test]
        public void Levels_round_trip_and_survive_odd_entries()
        {
            var store = Store();
            var levels = new SoundLevels();
            levels.SetVolume(SoundGroup.Music, 0.6f);
            levels.SetMuted(SoundGroup.World, true);
            levels.Save((k, v) => store[k] = v);
            var back = SoundLevels.Load(k => store.TryGetValue(k, out var v) ? v : null);
            Assert.That((back.Volume(SoundGroup.Music), back.IsMuted(SoundGroup.World), back.IsMuted(SoundGroup.Music)), Is.EqualTo((0.6f, true, false)));

            store["srishti.sound.music.volume"] = "{not a number";
            store["srishti.sound.alerts.volume"] = "7";
            store["srishti.sound.master.volume"] = "NaN";
            var odd = SoundLevels.Load(k => store.TryGetValue(k, out var v) ? v : null);
            Assert.That(odd.Volume(SoundGroup.Music), Is.EqualTo(SoundLevels.Defaults[SoundGroup.Music]));
            Assert.That(odd.Volume(SoundGroup.Alerts), Is.EqualTo(1));
            Assert.That(odd.Volume(SoundGroup.Master), Is.EqualTo(SoundLevels.Defaults[SoundGroup.Master]));
            Assert.That(() => SoundLevels.Load(_ => throw new System.InvalidOperationException()), Throws.Nothing);
        }

        [Test]
        public void Gain_mutes_to_zero_uses_a_squared_curve_and_includes_master()
        {
            var levels = new SoundLevels();
            levels.SetVolume(SoundGroup.Master, 1);
            levels.SetVolume(SoundGroup.Music, 0.5f);
            Assert.That(levels.Gain(SoundGroup.Music), Is.EqualTo(0.25f).Within(1e-6));
            levels.SetVolume(SoundGroup.Master, 0.5f);
            Assert.That(levels.Gain(SoundGroup.Music), Is.EqualTo(0.0625f).Within(1e-6));
            levels.SetMuted(SoundGroup.Master, true);
            Assert.That(levels.Gain(SoundGroup.Alerts), Is.EqualTo(0));
            levels.SetVolume(SoundGroup.Master, 0.8f);
            Assert.That(levels.IsMuted(SoundGroup.Master), Is.False, "turning up unmutes");
            levels.SetMuted(SoundGroup.World, true);
            Assert.That(levels.Gain(SoundGroup.World), Is.EqualTo(0));
        }

        [Test]
        public void Tracks_cycle_and_skip_failed_ones()
        {
            Assert.That(Music.Next(0, 2, new HashSet<int>()), Is.EqualTo(1));
            Assert.That(Music.Next(1, 2, new HashSet<int>()), Is.EqualTo(0));
            Assert.That(Music.Next(0, 2, new HashSet<int> { 1 }), Is.EqualTo(0));
            Assert.That(Music.Next(0, 2, new HashSet<int> { 0, 1 }), Is.EqualTo(-1));
            Assert.That(Music.Next(0, 1, new HashSet<int>()), Is.EqualTo(0));
            Assert.That(Music.Next(-1, 2, new HashSet<int>()), Is.EqualTo(0), "the first track after nothing");
        }

        [Test]
        public void The_playlist_keeps_valid_entries_and_rejects_paths_outside_the_folder()
        {
            var tracks = Music.Parse(@"{""tracks"": [
                { ""file"": ""a.mp3"", ""title"": ""A"" },
                { ""file"": ""../secret.mp3"" },
                { ""file"": ""sub/b.mp3"" },
                { ""file"": ""c.ogg"" },
                { ""file"": ""d.exe"" },
                { ""file"": 4 },
                ""e.mp3""
            ]}");
            Assert.That(tracks.Select(t => (t.File, t.Title)), Is.EqualTo(new[] { ("a.mp3", "A"), ("c.ogg", "c.ogg") }));
            Assert.That(Music.Parse("null"), Is.Empty);
            Assert.That(Music.Parse(@"{""tracks"": ""x""}"), Is.Empty);
            Assert.That(Music.Parse("{not json"), Is.Empty);
        }

        [Test]
        public void The_real_playlist_reads()
        {
            var json = System.IO.File.ReadAllText(System.IO.Path.Combine(TestContext.CurrentContext.TestDirectory, "../../../../../web/public/audio/music/playlist.json"));
            Assert.That(Music.Parse(json).Select(t => t.Title), Is.EqualTo(new[]
            {
                "Continuity of Life",
                "Generations of Dust",
                "Rise of Kingdom",
                "The Open Horizon",
                "Path to the Capitol",
            }));
        }

        [Test]
        public void Beds_overlap_by_up_to_six_seconds()
        {
            Assert.That(Music.ShouldHandOver(180, 100, false), Is.False);
            Assert.That(Music.ShouldHandOver(180, 174.5, false), Is.True);
            Assert.That(Music.ShouldHandOver(0, 0, true), Is.True);
            Assert.That(Music.ShouldHandOver(0, 0, false), Is.False, "length not known yet");
            Assert.That(Music.CrossfadeSpan(10), Is.EqualTo(6));
            Assert.That(Music.CrossfadeSpan(3), Is.EqualTo(3));
            Assert.That(Music.CrossfadeSpan(0.1), Is.EqualTo(0.5));
            Assert.That(Music.CrossfadeSpan(double.NaN), Is.EqualTo(0.5));
        }

        [Test]
        public void Fades_reach_most_of_the_way_in_their_time()
        {
            Assert.That(Music.Approach(0, 1, 0.8, 0.8), Is.GreaterThan(0.98f));
            Assert.That(Music.Approach(0, 1, 0.8, 0.1), Is.InRange(0.3f, 0.5f));
            Assert.That(Music.Approach(1, 0, 0, 0.01), Is.EqualTo(0));
        }

        [Test]
        public void Music_steps_back_while_an_alert_plays()
        {
            var duck = new Ducker();
            Assert.That(duck.Advance(0, 0.1), Is.EqualTo(1));
            duck.Duck(1, 2);
            duck.Advance(1.05, 0.05);
            Assert.That(duck.Advance(1.2, 0.15), Is.EqualTo(Ducker.Ducked).Within(1e-4), "down within 150 ms");
            Assert.That(duck.Advance(2.9, 0.1), Is.EqualTo(Ducker.Ducked), "held while it plays");
            duck.Advance(3.0, 0.1);
            Assert.That(duck.Gain, Is.InRange(0.5f, 0.6f), "comes back slowly");
            Assert.That(duck.Advance(4.6, 1.5), Is.EqualTo(1));
        }

        [Test]
        public void The_gate_applies_cooldown_overlap_and_budget()
        {
            var gate = new SoundGate();
            bool Admit(string kind, double ms, int priority, double cooldownMs = 0) => gate.Admit(kind, ms / 1000, priority, cooldownMs / 1000, 2);
            Assert.That(Admit("chronicle", 0, 5, 6000), Is.True);
            Assert.That(Admit("achievement", 500, 5), Is.False, "overlaps, not more important");
            Assert.That(Admit("milestone", 600, 1), Is.True, "cuts in");
            Assert.That(Admit("chronicle", 3000, 5, 6000), Is.False, "cooldown");
            Assert.That(Admit("a", 7000, 4), Is.True);
            Assert.That(Admit("b", 9000, 4), Is.True);
            Assert.That(Admit("c", 11000, 4), Is.False, "4 in 30 s");
            Assert.That(Admit("d", 12000, 1), Is.True, "milestones always get through");
        }

        [Test]
        public void Every_notice_has_its_sound()
        {
            foreach (AlertKind kind in System.Enum.GetValues(typeof(AlertKind))) Assert.That(AlertSounds.ByKind.ContainsKey(kind), kind.ToString());
            var folder = System.IO.Path.Combine(TestContext.CurrentContext.TestDirectory, "../../../../../web/public/audio/ui");
            foreach (var file in AlertSounds.Files) Assert.That(System.IO.File.Exists(System.IO.Path.Combine(folder, file)), file);
            var gate = new SoundGate();
            Assert.That(gate.Admit(AlertKind.Dawn, 0), Is.True);
            Assert.That(gate.Admit(AlertKind.Dawn, 30), Is.False, "a minute between dawns");
            Assert.That(AlertSounds.HeardAt(AlertKind.Chronicle, 10, false), Is.True);
            Assert.That(AlertSounds.HeardAt(AlertKind.Chronicle, 20, false), Is.False);
            Assert.That(AlertSounds.HeardAt(AlertKind.Season, 20, false), Is.True);
            Assert.That(AlertSounds.HeardAt(AlertKind.Season, 200, false), Is.False);
            Assert.That(AlertSounds.HeardAt(AlertKind.Milestone, 1, true), Is.True);
            Assert.That(AlertSounds.HeardAt(AlertKind.Loss, 1, true), Is.False);
        }

        [Test]
        public void Daylight_rises_at_dawn_and_falls_at_dusk()
        {
            Assert.That(Ambience.Daylight(2), Is.EqualTo(0));
            Assert.That(Ambience.Daylight(5.5), Is.EqualTo(0.5f).Within(1e-4));
            Assert.That(Ambience.Daylight(12), Is.EqualTo(1));
            Assert.That(Ambience.Daylight(18.5), Is.EqualTo(0.5f).Within(1e-4));
            Assert.That(Ambience.Daylight(22), Is.EqualTo(0));
            Assert.That(Ambience.Daylight(-12), Is.EqualTo(1));
            Assert.That(Ambience.Dawn(5.5), Is.EqualTo(1));
            Assert.That(Ambience.Dawn(12), Is.EqualTo(0));
        }

        [TestCase(AmbienceSlot.Wind)]
        [TestCase(AmbienceSlot.Water)]
        public void Made_up_sounds_loop_without_a_click(AmbienceSlot slot)
        {
            var samples = NoiseLoop.Make(slot, 7, 8000, 4);
            Assert.That(samples.Length, Is.EqualTo(8000 * 4 * 2));
            float most = 0, step = 0;
            for (var i = 0; i < samples.Length; i++)
            {
                most = System.Math.Max(most, System.Math.Abs(samples[i]));
                if (i >= 2) step = System.Math.Max(step, System.Math.Abs(samples[i] - samples[i - 2]));
            }
            Assert.That(most, Is.EqualTo(0.5f).Within(1e-4));
            for (var channel = 0; channel < 2; channel++)
                Assert.That(System.Math.Abs(samples[channel] - samples[samples.Length - 2 + channel]), Is.LessThanOrEqualTo(step), "the seam is no bigger a step than any inside");
            Assert.That(NoiseLoop.Make(slot, 7, 8000, 4), Is.EqualTo(samples), "the same each time");
            Assert.That(() => NoiseLoop.Make(AmbienceSlot.Birds, 1), Throws.ArgumentException);
        }

        static TerrainGrid Grid(int size, System.Func<int, int, TerrainKind> kind)
        {
            var grid = new TerrainGrid { Width = size, Height = size, Tiles = new TerrainKind[size * size], Elevation = new float[size * size] };
            for (var y = 0; y < size; y++)
            for (var x = 0; x < size; x++)
                grid.Tiles[y * size + x] = kind(x, y);
            return grid;
        }

        [Test]
        public void Surroundings_count_the_land_and_find_water()
        {
            var grid = Grid(100, (x, y) => x == 70 ? TerrainKind.Water : x < 50 ? TerrainKind.Forest : TerrainKind.Hill);
            var near = Nearby.Around(grid, 50, 50.5f, 30, 1);
            Assert.That(near.Forest, Is.InRange(0.45f, 0.55f));
            Assert.That(near.High, Is.InRange(0.4f, 0.5f));
            Assert.That(near.WaterTiles, Is.EqualTo(20.5f).Within(0.01));
            Assert.That((near.WaterX, near.WaterY), Is.EqualTo((70.5f, 50.5f)));
            near.Near(new[] { new SettlementSummary { X = 50, Y = 80, Radius = 10, Residents = 40 }, new SettlementSummary { X = 50, Y = 52.5f, Radius = 1, Residents = 3 } }, 50, 50.5f);
            Assert.That((near.SettlementTiles, near.Residents), Is.EqualTo((1f, 3)));
            Assert.That(float.IsInfinity(Nearby.Around(Grid(10, (_, _) => TerrainKind.Grass), 5, 5).WaterTiles), Is.True);
        }

        [Test]
        public void The_world_sounds_follow_land_hour_and_height()
        {
            var woods = new Nearby { Forest = 0.9f, Open = 0.1f, WaterTiles = 3, SettlementTiles = float.PositiveInfinity };
            var noon = Ambience.Mix(woods, 12, 2);
            var midnight = Ambience.Mix(woods, 0, 2);
            Assert.That(noon[AmbienceSlot.Birds], Is.GreaterThan(0.9f));
            Assert.That(noon[AmbienceSlot.Insects], Is.EqualTo(0));
            Assert.That(midnight[AmbienceSlot.Birds], Is.EqualTo(0));
            Assert.That(midnight[AmbienceSlot.Insects], Is.GreaterThan(0.9f));
            Assert.That(noon[AmbienceSlot.Water], Is.GreaterThan(0.9f), "a stream close by");
            Assert.That(noon[AmbienceSlot.Crowd], Is.EqualTo(0));

            var village = new Nearby { Open = 1, WaterTiles = float.PositiveInfinity, SettlementTiles = 0, Residents = 60 };
            Assert.That(Ambience.Mix(village, 12, 2)[AmbienceSlot.Crowd], Is.EqualTo(1));
            var outside = village;
            outside.SettlementTiles = 45;
            Assert.That(Ambience.Mix(outside, 12, 2)[AmbienceSlot.Crowd], Is.EqualTo(0));
            var hamlet = village;
            hamlet.Residents = 6;
            Assert.That(Ambience.Mix(hamlet, 12, 2)[AmbienceSlot.Crowd], Is.EqualTo(0.2f).Within(1e-4));

            var ridge = new Nearby { High = 1, WaterTiles = float.PositiveInfinity, SettlementTiles = float.PositiveInfinity };
            Assert.That(Ambience.Mix(ridge, 12, 2)[AmbienceSlot.Wind], Is.GreaterThan(Ambience.Mix(village, 12, 2)[AmbienceSlot.Wind]));

            var high = Ambience.Mix(woods, 12, 800);
            Assert.That(high[AmbienceSlot.Birds] + high[AmbienceSlot.Water] + high[AmbienceSlot.Insects], Is.EqualTo(0), "too far up to hear the ground");
            Assert.That(high[AmbienceSlot.Wind], Is.EqualTo(1));
        }
    }
}
