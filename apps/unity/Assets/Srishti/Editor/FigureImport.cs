using System.IO;
using System.Linq;
using Srishti.Core.Figures;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;

namespace Srishti.Editor
{
    /// <summary>
    /// Imports people and animals, and builds from each model what the client shows: an animator with one
    /// state per clip, and a prefab. Run it again after exporting a model anew.
    /// </summary>
    public sealed class FigureImport : AssetPostprocessor
    {
        const string Models = "Assets/Srishti/Art/Models/Figures/", Made = "Assets/Srishti/Art/Figures/";
        static readonly string[] Kinds = { "Human", "Deer", "Boar", "Wolf", "Rabbit" };

        void OnPreprocessModel()
        {
            if (!assetPath.StartsWith(Models)) return;
            var model = (ModelImporter)assetImporter;
            model.materialImportMode = ModelImporterMaterialImportMode.None;
            model.bakeAxisConversion = true;
            model.importCameras = model.importLights = model.importBlendShapes = model.importVisibility = false;
            model.isReadable = false;
            model.animationType = ModelImporterAnimationType.Generic;
            model.avatarSetup = ModelImporterAvatarSetup.CreateFromThisModel;
            // Bones are worked out off the main thread and have no objects of their own.
            model.optimizeGameObjects = true;
            model.skinWeights = ModelImporterSkinWeights.Standard;
            model.animationCompression = ModelImporterAnimationCompression.Optimal;
            model.animationRotationError = 0.2f;
            model.animationPositionError = 0.2f;
        }

        void OnPreprocessAnimation()
        {
            if (!assetPath.StartsWith(Models)) return;
            var model = (ModelImporter)assetImporter;
            var clips = model.defaultClipAnimations;
            foreach (var clip in clips)
            {
                // "Srishti_Rig|walk" from Blender.
                clip.name = clip.name.Split('|').Last();
                clip.loopTime = true;
            }
            model.clipAnimations = clips;
        }

        [MenuItem("Srishti/Build figures")]
        public static void Build()
        {
            foreach (var kind in Kinds) Build(kind);
            AssetDatabase.SaveAssets();
        }

        static void Build(string kind)
        {
            var path = $"{Models}{kind}.fbx";
            AssetDatabase.ImportAsset(path, ImportAssetOptions.ForceUpdate);
            var clips = AssetDatabase.LoadAllAssetsAtPath(path).OfType<AnimationClip>().Where(c => !c.name.StartsWith("__")).ToDictionary(c => c.name);
            var wanted = kind == "Human" ? HumanClips.All : AnimalClips.All;
            var missing = wanted.Where(w => !clips.ContainsKey(w)).ToList();
            if (missing.Count > 0) throw new InvalidDataException($"{path} has no {string.Join(", ", missing)}");

            // An animator that exists is filled anew, so that what refers to it still does.
            var animator = AssetDatabase.LoadAssetAtPath<AnimatorController>($"{Made}{kind}.controller");
            if (animator == null) animator = AnimatorController.CreateAnimatorControllerAtPath($"{Made}{kind}.controller");
            var states = animator.layers[0].stateMachine;
            foreach (var old in states.states) states.RemoveState(old.state);
            foreach (var name in wanted)
            {
                var state = states.AddState(name);
                state.motion = clips[name];
                state.writeDefaultValues = false;
            }
            EditorUtility.SetDirty(animator);
            AssetDatabase.SaveAssets();

            // Models look back, along -Z, so they are turned around inside what the client moves.
            var holder = new GameObject(kind);
            var figure = (GameObject)PrefabUtility.InstantiatePrefab(AssetDatabase.LoadAssetAtPath<GameObject>(path), holder.transform);
            figure.transform.localRotation = Quaternion.Euler(0, 180, 0) * figure.transform.localRotation;
            try
            {
                var plays = figure.GetComponent<Animator>();
                plays.runtimeAnimatorController = animator;
                plays.applyRootMotion = false;
                plays.cullingMode = AnimatorCullingMode.CullCompletely;
                var material = AssetDatabase.LoadAssetAtPath<Material>($"Assets/Srishti/Art/Materials/{(kind == "Human" ? "Human" : "Animal")}.mat");
                foreach (var skin in figure.GetComponentsInChildren<SkinnedMeshRenderer>())
                {
                    skin.sharedMaterial = material;
                    skin.updateWhenOffscreen = false;
                    skin.skinnedMotionVectors = false;
                    skin.lightProbeUsage = UnityEngine.Rendering.LightProbeUsage.Off;
                    skin.reflectionProbeUsage = UnityEngine.Rendering.ReflectionProbeUsage.Off;
                    // Room for every pose: lying down, arms up.
                    var all = skin.localBounds;
                    all.Expand(all.size.magnitude * 0.6f);
                    skin.localBounds = all;
                }
                PrefabUtility.SaveAsPrefabAsset(holder, $"{Made}{kind}.prefab");
            }
            finally
            {
                Object.DestroyImmediate(holder);
            }
        }
    }
}
