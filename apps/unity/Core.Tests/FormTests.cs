using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class FormTests
    {
        [TestCase("500", 500)]
        [TestCase(" ₹ 12.5 ", 12.5)]
        [TestCase("0", 0)]
        public void A_cap_is_an_amount_or_nothing(string text, double rupees)
        {
            Assert.That(Forms.TryCap(text, out var cap, out var problem), Is.True, problem);
            Assert.That(cap, Is.EqualTo(rupees));
        }

        [TestCase("")]
        [TestCase("-5")]
        [TestCase("lots")]
        [TestCase("1e999")]
        public void Other_caps_are_refused(string text)
        {
            Assert.That(Forms.TryCap(text, out _, out var problem), Is.False);
            Assert.That(problem, Is.EqualTo(Forms.BadCap));
        }

        [Test]
        public void Limits_keep_what_is_left_empty()
        {
            Assert.That(Forms.TryLimits("120", "", out var humans, out var animals, out _), Is.True);
            Assert.That((humans, animals), Is.EqualTo(((int?)120, (int?)null)));
            Assert.That(Forms.TryLimits(" ", "40", out humans, out animals, out _), Is.True);
            Assert.That((humans, animals), Is.EqualTo(((int?)null, (int?)40)));
        }

        [TestCase("", "")]
        [TestCase("0", "")]
        [TestCase("12.5", "")]
        [TestCase("-3", "10")]
        [TestCase("10", "many")]
        public void Limits_must_be_whole_and_above_zero(string humans, string animals)
        {
            Assert.That(Forms.TryLimits(humans, animals, out var h, out var a, out var problem), Is.False);
            Assert.That((h, a, problem), Is.EqualTo(((int?)null, (int?)null, Forms.BadLimits)));
        }

        [Test]
        public void Refusals_point_to_the_token()
        {
            Assert.That(Forms.Refusal(401, "unauthorized"), Is.EqualTo("Admin token required: enter it in Settings."));
            Assert.That(Forms.Refusal(400, "max_humans too large"), Is.EqualTo("max_humans too large"));
            Assert.That(Forms.Refusal(503, ""), Is.EqualTo("The host refused (503)."));
        }

        [Test]
        public void Models_start_with_the_world_default()
        {
            var registry = new ModelsResponse
            {
                DefaultModel = "local",
                Models =
                {
                    new ModelInfo { Id = "local", Provider = "ollama", Available = true },
                    new ModelInfo { Id = "big", Provider = "openrouter", Available = false, Reason = "no key" },
                },
            };
            var choices = Forms.Models(registry);
            Assert.That(choices.Select(c => c.Label), Is.EqualTo(new[] { "world default (local)", "local (ollama)", "big (openrouter, unavailable)" }));
            Assert.That(choices.Select(c => c.Id), Is.EqualTo(new[] { null, "local", "big" }));
            Assert.That(choices[2].Reason, Is.EqualTo("no key"));
            Assert.That(Forms.Chosen(choices, "big"), Is.EqualTo(2));
            Assert.That(Forms.Chosen(choices, null), Is.EqualTo(0));
            Assert.That(Forms.Chosen(choices, "gone"), Is.EqualTo(0));
        }

        [Test]
        public void Limits_say_how_full_the_world_is()
        {
            Assert.That(Forms.Limits(new WorldStatus()), Is.Empty, "the host sets none");
            var status = new WorldStatus
            {
                Humans = 300, MaxHumans = 300, MaxAnimals = 2000, Animals = new Dictionary<string, int> { ["deer"] = 900, ["wolf"] = 345 },
                Cognition = new CognitionStatus { Enabled = true, DailyCeiling = 5000, ThoughtsToday = 1234, HeldBack = 7 },
            };
            Assert.That(Forms.Limits(status).Select(b => (b.Text, b.Tone)), Is.EqualTo(new[]
            {
                ("People 300 of 300 · animals 1,245 of 2,000", Tone.Plain),
                ("At the limit: no new births until someone dies or it is raised.", Tone.Fair),
                ("Deliberations today 1,234 of 5,000 · 7 routine held back", Tone.Plain),
            }));
        }
    }
}
