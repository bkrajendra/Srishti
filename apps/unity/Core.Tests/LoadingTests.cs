using System;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Hud;
using Srishti.Core.Net;

namespace Srishti.Core.Tests
{
    public class LoadingTests
    {
        static readonly LoadStage[] All = (LoadStage[])Enum.GetValues(typeof(LoadStage));

        [Test]
        public void The_weights_add_up_to_one_and_cover_every_stage()
        {
            Assert.That(LoadProgress.Stages.Sum(s => s.Weight), Is.EqualTo(1).Within(1e-5));
            Assert.That(LoadProgress.Stages.Select(s => s.Stage), Is.EqualTo(All));
            Assert.That(LoadProgress.Stages.All(s => s.Weight > 0 && s.Line.Length > 0));
        }

        [Test]
        public void Progress_never_goes_back_whatever_is_reported()
        {
            var load = new LoadProgress();
            var random = new Random(5);
            float done = 0, shown = 0;
            for (var i = 0; i < 2000; i++)
            {
                load.Report(All[random.Next(All.Length)], (float)random.NextDouble() * 1.3f - 0.2f);
                load.Advance((float)random.NextDouble() * 0.05f);
                Assert.That(load.Done, Is.GreaterThanOrEqualTo(done));
                Assert.That(load.Shown, Is.InRange(shown, load.Done));
                (done, shown) = (load.Done, load.Shown);
            }
            load.Report(LoadStage.Land, float.NaN);
            Assert.That(load.Done, Is.EqualTo(done));
        }

        [Test]
        public void It_is_whole_only_when_every_stage_is()
        {
            var load = new LoadProgress();
            foreach (var stage in All.Skip(1)) load.Report(stage, 1);
            Assert.That(load.IsComplete, Is.False);
            Assert.That(load.Done, Is.LessThan(1));
            Assert.That(load.Line, Is.EqualTo("Connecting to host…"));
            load.Report(LoadStage.Connect, 1);
            Assert.That(load.IsComplete);
            Assert.That(load.Done, Is.EqualTo(1));
            load.Restart();
            Assert.That((load.Done, load.Shown, load.IsComplete), Is.EqualTo((0f, 0f, false)));
        }

        [Test]
        public void The_line_tells_the_first_unfinished_stage()
        {
            var load = new LoadProgress();
            foreach (var (stage, _, line) in LoadProgress.Stages)
            {
                Assert.That(load.Line, Is.EqualTo(line));
                load.Report(stage, 0.5f);
                Assert.That(load.Line, Is.EqualTo(line));
                load.Report(stage, 1);
            }
            Assert.That(load.Line, Is.EqualTo("Ready"));
        }

        [Test]
        public void The_bar_reaches_the_end_but_not_at_once()
        {
            var load = new LoadProgress();
            foreach (var stage in All) load.Report(stage, 1);
            var seconds = 0f;
            for (; load.Shown < 1 && seconds < 20; seconds += 1 / 60f) load.Advance(1 / 60f);
            Assert.That(load.Shown, Is.EqualTo(1));
            Assert.That(seconds, Is.InRange(LoadProgress.LeastSeconds, LoadProgress.LeastSeconds + 1.5f));
        }

        [Test]
        public void Leaf_i_appears_at_i_sevenths()
        {
            for (var i = 0; i < Logo.Leaves; i++)
            {
                var at = i / (float)Logo.Leaves;
                Assert.That(Logo.Growth(i, at), Is.EqualTo(0).Within(1e-5));
                Assert.That(Logo.Growth(i, at + 0.02f), Is.GreaterThan(0));
                Assert.That(Logo.Growth(i, at + 1f / Logo.Leaves), Is.EqualTo(1).Within(1e-5));
                Assert.That(Logo.Growth(i, 1), Is.EqualTo(1));
            }
        }

        [Test]
        public void A_leaf_unfurls_steadily_to_its_full_size()
        {
            var before = Logo.Unfurl(0);
            Assert.That((before.Length, before.Width), Is.EqualTo((0f, 0f)));
            for (var g = 0.05f; g <= 1; g += 0.05f)
            {
                var now = Logo.Unfurl(g);
                Assert.That(now.Length, Is.GreaterThanOrEqualTo(before.Length));
                Assert.That(now.Width, Is.GreaterThanOrEqualTo(before.Width));
                before = now;
            }
            Assert.That(Logo.Unfurl(1), Is.EqualTo((1f, 1f, 0f)));
        }

        [Test]
        public void The_leaves_stand_evenly_around_the_drop_with_the_yellow_one_on_top()
        {
            var angles = Logo.All.Select(l => (l.Angle + 360) % 360).OrderBy(a => a).ToList();
            for (var i = 0; i < Logo.Leaves; i++) Assert.That(angles[i], Is.EqualTo(i * 360f / Logo.Leaves).Within(1e-3));
            Assert.That(Logo.All[^1].Angle, Is.EqualTo(0));
            Assert.That(Logo.All[^1].Colour.X, Is.EqualTo(0xf7 / 255f).Within(1e-4));
            Assert.That(IconPaths.Parse(Logo.DropPath), Has.Count.EqualTo(1));
        }

        static ConnectionState State(ConnectionPhase phase, string reason = null, double retry = 0) =>
            new() { Phase = phase, Reason = reason, RetryIn = TimeSpan.FromSeconds(retry), Attempt = reason == null ? 0 : 1 };

        [Test]
        public void A_host_that_cannot_be_reached_is_told_until_it_can()
        {
            var problem = new LoadProblem();
            void Step(ConnectionState state, bool received = false) => problem.Advance("here:1", true, state, received, 0.1f);
            Step(State(ConnectionPhase.Connecting));
            Assert.That(problem.Text, Is.Null);
            Step(State(ConnectionPhase.Disconnected, "Refused.\r\n      \0 ", 2.2));
            Assert.That((problem.Text, problem.Next), Is.EqualTo(("Can't reach the host at here:1. Refused.", "Next try in 3 s.")));
            Step(State(ConnectionPhase.Connecting));
            Assert.That((problem.Text, problem.Next), Is.EqualTo(("Can't reach the host at here:1. Refused.", "Trying again…")), "it does not flicker");
            Step(State(ConnectionPhase.Connected));
            Assert.That(problem.Text, Is.Null);
            Step(State(ConnectionPhase.Connected), true);
            Assert.That(problem.Text, Is.Null);
        }

        [Test]
        public void Silence_a_wrong_version_and_a_bad_address_are_told_too()
        {
            foreach (var phase in new[] { ConnectionPhase.Connecting, ConnectionPhase.Connected })
            {
                var problem = new LoadProblem();
                problem.Advance("here:1", true, State(phase), false, LoadProblem.PatienceSeconds - 1);
                Assert.That(problem.Text, Is.Null);
                problem.Advance("here:1", true, State(phase), false, 2);
                Assert.That(problem.Text, Does.Contain("here:1"));
            }
            var other = new LoadProblem();
            other.Advance("here:1", true, State(ConnectionPhase.Incompatible, "It speaks version 9."), false, 0);
            Assert.That((other.Text, other.Next), Is.EqualTo(("This client can't show the world at here:1. It speaks version 9.", (string)null)));
            other.Restart();
            Assert.That(other.Text, Is.Null);
            other.Advance("::", false, State(ConnectionPhase.Connecting), false, 0);
            Assert.That(other.Text, Does.Contain("not a host address"));
        }
    }
}
