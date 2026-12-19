using System.IO;
using UnityEditor;
using UnityEditor.Build;
using UnityEditor.Build.Reporting;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Editor
{
    /// <summary>
    /// Builds the client for browsers into Builds/web. It needs WebGPU: WebGL has none of the buffers the
    /// plants, people and buildings are drawn from. From the command line:
    /// <c>Unity -batchmode -projectPath apps/unity -buildTarget WebGL -executeMethod Srishti.Editor.WebBuild.Run</c>
    /// </summary>
    public static class WebBuild
    {
        public const string Folder = "Builds/web";

        [MenuItem("Srishti/Build for the web")]
        public static void Run()
        {
            PlayerSettings.SetUseDefaultGraphicsAPIs(BuildTarget.WebGL, false);
            PlayerSettings.SetGraphicsAPIs(BuildTarget.WebGL, new[] { GraphicsDeviceType.WebGPU });
            PlayerSettings.WebGL.template = "PROJECT:Srishti";
            // The server sends the files with Content-Encoding: br (apps/unity/web/nginx.conf).
            PlayerSettings.WebGL.compressionFormat = WebGLCompressionFormat.Brotli;
            PlayerSettings.WebGL.decompressionFallback = false;
            EditorUserBuildSettings.SetPlatformSettings("WebGL", "CodeOptimization", "RuntimeSpeed");
            AssetDatabase.SaveAssets();

            // What an earlier build left must not reach the server.
            if (Directory.Exists(Folder)) Directory.Delete(Folder, true);
            var report = BuildPipeline.BuildPlayer(new BuildPlayerOptions
            {
                scenes = new[] { "Assets/Srishti/Scenes/World.unity" },
                locationPathName = Folder,
                target = BuildTarget.WebGL,
                targetGroup = BuildTargetGroup.WebGL,
            });
            var done = report.summary.result == BuildResult.Succeeded;
            Debug.Log($"[srishti] Web build: {report.summary.result}, {report.summary.totalErrors} errors, {report.summary.totalTime:hh\\:mm\\:ss}");
            if (Application.isBatchMode) EditorApplication.Exit(done ? 0 : 1);
        }
    }
}
