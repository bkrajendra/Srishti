using NUnit.Framework;
using Srishti.Core.Json;
using Srishti.Core.Net;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class AdminTests
    {
        [TestCase(401, true, AdminAccess.Locked)]
        [TestCase(401, false, AdminAccess.Locked)]
        [TestCase(422, true, AdminAccess.Granted)]
        [TestCase(422, false, AdminAccess.NotNeeded)]
        [TestCase(0, true, AdminAccess.Unknown)]
        [TestCase(200, true, AdminAccess.Unknown)]
        [TestCase(403, true, AdminAccess.Unknown)]
        [TestCase(502, true, AdminAccess.Unknown)]
        public void OnlyTheHostsOwnAnswerOpensTheControls(long status, bool withToken, AdminAccess access) =>
            Assert.That(Admin.Read(status, withToken), Is.EqualTo(access));

        [Test]
        public void TheQuestionIsAStepOfNoTicks() => Assert.That(SrishtiJson.Write(new StepRequest { Ticks = 0 }), Is.EqualTo("{\"ticks\":0}"));

        [TestCase("a1b2-c3.d4~", true)]
        [TestCase("", false)]
        [TestCase(null, false)]
        [TestCase("two words", false)]
        [TestCase("line\nbreak", false)]
        [TestCase("₹", false)]
        public void ATokenIsVisibleAscii(string text, bool can) => Assert.That(Admin.CanBeToken(text), Is.EqualTo(can));
    }
}
