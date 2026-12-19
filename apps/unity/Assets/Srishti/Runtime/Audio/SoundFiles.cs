using System;
using System.IO;
using System.Linq;
using Srishti.Runtime.Net;
using UnityEngine;
using UnityEngine.Networking;

namespace Srishti.Runtime.Audio
{
    /// <summary>
    /// Where the sound files are: the web observer's apps/web/public/audio in the Editor, a copy in
    /// StreamingAssets/audio in a built player (Editor/AudioCopy.cs). Files are read as they are,
    /// so new ones need no import. In a browser they are addresses instead, and files.txt beside them
    /// (written by AudioCopy) says which there are.
    /// </summary>
    public static class SoundFiles
    {
        public static string Root =>
            Application.isEditor
                ? Path.GetFullPath(Path.Combine(Application.dataPath, "../../web/public/audio"))
                : Join(Application.streamingAssetsPath, "audio");

        public const string ListFile = "files.txt";

        /// <summary>What there is, as folder/file; only in a browser.</summary>
        static string[] _listed = Array.Empty<string>();

        static string Join(params string[] parts) => WebPage.IsOne ? string.Join("/", parts) : Path.Combine(parts);

        public static string PathOf(string folder, string file) => Join(Root, folder, file);

        /// <summary>To be awaited before anything else is asked.</summary>
        public static async Awaitable Find()
        {
            if (WebPage.IsOne) _listed = (await Fetch(Join(Root, ListFile)) ?? "").Split('\n', StringSplitOptions.RemoveEmptyEntries);
        }

        static bool Exists(string path) => WebPage.IsOne ? _listed.Any(f => path == Join(Root, f)) : File.Exists(path);

        static async Awaitable<string> Fetch(string address)
        {
            using var request = UnityWebRequest.Get(address);
            await request.SendWebRequest();
            return request.result == UnityWebRequest.Result.Success ? request.downloadHandler.text : null;
        }

        /// <summary>The variants of a sound in a folder, as <c>name_01.ogg</c>, <c>name_02.mp3</c>.</summary>
        public static string[] Variants(string folder, string name)
        {
            var dir = Join(Root, folder);
            string[] files;
            if (WebPage.IsOne) files = _listed.Where(f => f.StartsWith($"{folder}/{name}_", StringComparison.Ordinal)).Select(f => Join(Root, f)).ToArray();
            else if (Directory.Exists(dir)) files = Directory.GetFiles(dir, name + "_*");
            else return Array.Empty<string>();
            return files
                .Where(f => Path.GetExtension(f).ToLowerInvariant() is ".ogg" or ".mp3" or ".wav")
                .OrderBy(f => f, StringComparer.Ordinal)
                .ToArray();
        }

        public static async Awaitable<string> Text(string path) =>
            !Exists(path) ? null : WebPage.IsOne ? await Fetch(path) : File.ReadAllText(path);

        /// <summary>Reads a sound; long ones are streamed rather than held whole. Null when it can't be read.</summary>
        public static async Awaitable<AudioClip> Load(string path, bool stream)
        {
            if (!Exists(path)) return null;
            var type = Path.GetExtension(path).ToLowerInvariant() switch
            {
                ".mp3" => AudioType.MPEG,
                ".ogg" => AudioType.OGGVORBIS,
                ".wav" => AudioType.WAV,
                _ => AudioType.UNKNOWN,
            };
            using var request = UnityWebRequestMultimedia.GetAudioClip(new Uri(path).AbsoluteUri, type);
            var handler = (DownloadHandlerAudioClip)request.downloadHandler;
            // A browser hands over whole files only.
            handler.streamAudio = stream && !WebPage.IsOne;
            handler.compressed = stream;
            await request.SendWebRequest();
            if (request.result != UnityWebRequest.Result.Success)
            {
                Debug.LogWarning($"[srishti] Sound {Path.GetFileName(path)} could not be read: {request.error}");
                return null;
            }
            var clip = handler.audioClip;
            if (clip != null) clip.name = Path.GetFileNameWithoutExtension(path);
            return clip;
        }
    }
}
