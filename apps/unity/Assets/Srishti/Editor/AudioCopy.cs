using System.IO;
using UnityEditor;
using UnityEditor.Build;
using UnityEditor.Build.Reporting;
using UnityEngine;

namespace Srishti.Editor
{
    /// <summary>
    /// The music and alert sounds live once, in the web observer's apps/web/public/audio. In the
    /// Editor the client reads them there; a built player gets a copy in StreamingAssets/audio
    /// (not in git), so a new bed only needs its file and a line in playlist.json.
    /// </summary>
    sealed class AudioCopy : IPreprocessBuildWithReport
    {
        public int callbackOrder => 0;

        public void OnPreprocessBuild(BuildReport report)
        {
            var from = Path.GetFullPath(Path.Combine(Application.dataPath, "../../web/public/audio"));
            var to = Path.Combine(Application.dataPath, "StreamingAssets/audio");
            if (!Directory.Exists(from))
            {
                Debug.LogWarning($"[srishti] No sounds at {from}; the player will be silent.");
                return;
            }
            if (Directory.Exists(to)) Directory.Delete(to, true);
            foreach (var file in Directory.GetFiles(from, "*", SearchOption.AllDirectories))
            {
                var ext = Path.GetExtension(file).ToLowerInvariant();
                if (ext is not (".mp3" or ".ogg" or ".wav" or ".json")) continue;
                var target = Path.Combine(to, Path.GetRelativePath(from, file));
                Directory.CreateDirectory(Path.GetDirectoryName(target)!);
                File.Copy(file, target, true);
            }
            AssetDatabase.Refresh();
        }
    }
}
