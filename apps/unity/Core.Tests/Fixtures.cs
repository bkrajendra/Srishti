using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using NUnit.Framework;
using Srishti.Core.Json;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    /// <summary>Messages recorded from a real host by tools/record-fixtures.mjs.</summary>
    static class Fixtures
    {
        public static string Text(string name) =>
            File.ReadAllText(Path.Combine(TestContext.CurrentContext.TestDirectory, "Fixtures", name));

        public static List<string> Raw(string name)
        {
            using var reader = new JsonTextReader(new StringReader(Text(name))) { DateParseHandling = DateParseHandling.None };
            return JArray.Load(reader).Select(m => m.ToString(Formatting.None)).ToList();
        }

        public static List<ServerEnvelope> Messages(string name)
        {
            var reader = new EnvelopeReader();
            return Raw(name).Select(m => reader.Read(m)).ToList();
        }

        /// <summary>A file of the repository this project sits in.</summary>
        public static string Source(string path)
        {
            for (var dir = new DirectoryInfo(TestContext.CurrentContext.TestDirectory); dir != null; dir = dir.Parent)
            {
                var file = Path.Combine(dir.FullName, path);
                if (File.Exists(file)) return File.ReadAllText(file).Replace("\r\n", "\n");
            }
            throw new FileNotFoundException(path);
        }
    }
}
