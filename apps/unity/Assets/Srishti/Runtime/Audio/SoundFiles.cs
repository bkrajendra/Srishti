using System;
using System.IO;
using System.Linq;
using UnityEngine;
using UnityEngine.Networking;

namespace Srishti.Runtime.Audio
{
    /// <summary>
    /// Where the sound files are: the web observer's apps/web/public/audio in the Editor, a copy in
    /// StreamingAssets/audio in a built player (Editor/AudioCopy.cs). Files are read as they are,
    /// so new ones need no import.
    /// </summary>
    public static class SoundFiles
    {
        public static string Root =>
            Application.isEditor
                ? Path.GetFullPath(Path.Combine(Application.dataPath, "../../web/public/audio"))
                : Path.Combine(Application.streamingAssetsPath, "audio");

        public static string PathOf(string folder, string file) => Path.Combine(Root, folder, file);

        /// <summary>The variants of a sound in a folder, as <c>name_01.ogg</c>, <c>name_02.mp3</c>.</summary>
        public static string[] Variants(string folder, string name)
        {
            var dir = Path.Combine(Root, folder);
            if (!Directory.Exists(dir)) return Array.Empty<string>();
            return Directory.GetFiles(dir, name + "_*")
                .Where(f => Path.GetExtension(f).ToLowerInvariant() is ".ogg" or ".mp3" or ".wav")
                .OrderBy(f => f, StringComparer.Ordinal)
                .ToArray();
        }

        public static string Text(string path) => File.Exists(path) ? File.ReadAllText(path) : null;

        /// <summary>Reads a sound; long ones are streamed rather than held whole. Null when it can't be read.</summary>
        public static async Awaitable<AudioClip> Load(string path, bool stream)
        {
            if (!File.Exists(path)) return null;
            var type = Path.GetExtension(path).ToLowerInvariant() switch
            {
                ".mp3" => AudioType.MPEG,
                ".ogg" => AudioType.OGGVORBIS,
                ".wav" => AudioType.WAV,
                _ => AudioType.UNKNOWN,
            };
            using var request = UnityWebRequestMultimedia.GetAudioClip(new Uri(path).AbsoluteUri, type);
            var handler = (DownloadHandlerAudioClip)request.downloadHandler;
            handler.streamAudio = stream;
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
