// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System.Globalization;
using System.IO;
using Newtonsoft.Json;
using Newtonsoft.Json.Serialization;

namespace Srishti.Core.Json
{
    /// <summary>JSON the way the host writes it: snake_case names, unknown fields ignored, nulls left out.</summary>
    public static class SrishtiJson
    {
        static readonly DefaultContractResolver Resolver = new()
        {
            NamingStrategy = new SnakeCaseNamingStrategy(processDictionaryKeys: false, overrideSpecifiedNames: false),
        };

        static readonly JsonSerializer Serializer = JsonSerializer.Create(Settings());

        public static JsonSerializerSettings Settings() => new()
        {
            ContractResolver = Resolver,
            Converters = { new SnakeCaseEnumConverter() },
            NullValueHandling = NullValueHandling.Ignore,
            MissingMemberHandling = MissingMemberHandling.Ignore,
            DateParseHandling = DateParseHandling.None,
            Culture = CultureInfo.InvariantCulture,
        };

        public static T Parse<T>(string json) => Parse<T>(new StringReader(json));

        public static T Parse<T>(TextReader json)
        {
            using var reader = new JsonTextReader(json);
            return Serializer.Deserialize<T>(reader);
        }

        public static string Write(object value)
        {
            using var text = new StringWriter(CultureInfo.InvariantCulture);
            Serializer.Serialize(text, value);
            return text.ToString();
        }
    }
}
