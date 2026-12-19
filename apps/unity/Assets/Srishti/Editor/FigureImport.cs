using System.IO;
using System.Linq;
using Srishti.Core.Figures;
using Srishti.Core.Protocol;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;

namespace Srishti.Editor
{
    /// <summary>
    /// Imports people and animals, and builds from each model what the client shows: an animator with one
    /// state per clip, and a prefab; for people one for each look of <see cref="Outfits"/>. Run it again after exporting a model anew.
    /// People have places for things (<see cref="Sockets"/>), which their clips move.
    /// </summary>
    public sealed class FigureImport : AssetPostprocessor
    {
        const string Models = "Assets/Srishti/Art/Models/Figures/", Made = "Assets/Srishti/Art/Figures/", Things = "Assets/Srishti/Art/Models/Props/";
        /// <summary>The bones for what people hold in the right and left hand and on the head.</summary>
        static readonly string[] Sockets = { "hold_r", "hold_l", "hold_head" };
        static readonly string[] Animals = { "Deer", "Boar", "Wolf", "Rabbit" };

        void OnPreprocessModel()
        {
            var isThing = assetPath.StartsWith(Things);
            if (!isThing && !assetPath.StartsWith(Models)) return;
            var model = (ModelImporter)assetImporter;
            model.materialImportMode = ModelImporterMaterialImportMode.None;
            // Things stand in the hands as they do here only if both are turned the same way.
            model.bakeAxisConversion = true;
            model.importCameras = model.importLights = model.importBlendShapes = model.importVisibility = false;
            model.isReadable = false;
            if (isThing)
            {
                model.animationType = ModelImporterAnimationType.None;
                model.importAnimation = false;
                return;
            }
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

        /// <summary>Keeps objects for the bones that things hang on; the others have none.</summary>
        static void Expose(string model)
        {
            var importer = (ModelImporter)AssetImporter.GetAtPath($"{Models}{model}.fbx");
            var paths = importer.transformPaths.Where(p => Sockets.Contains(p.Split('/').Last())).ToArray();
            if (paths.Length != Sockets.Length) throw new InvalidDataException($"{model} has {paths.Length} of {Sockets.Length} places for things");
            if (importer.extraExposedTransformPaths.OrderBy(p => p).SequenceEqual(paths.OrderBy(p => p))) return;
            importer.extraExposedTransformPaths = paths;
            importer.SaveAndReimport();
        }

        [MenuItem("Srishti/Build figures")]
        public static void Build()
        {
            foreach (var sex in new[] { Sex.Male, Sex.Female })
            {
                var body = Outfits.Body(sex);
                Expose(body);
                var animator = Animate(body, HumanClips.All);
                foreach (var set in Outfits.All)
                    for (var look = 0; look < set.Looks(sex); look++)
                        Make(body, animator, Outfits.Prefab(sex, set, look), "Human", Outfits.Mesh(set, look));
            }
            foreach (var kind in Animals) Make(kind, Animate(kind, AnimalClips.All), kind, "Animal", null);
            AssetDatabase.SaveAssets();
        }

        static AnimatorController Animate(string model, string[] wanted)
        {
            var path = $"{Models}{model}.fbx";
            AssetDatabase.ImportAsset(path, ImportAssetOptions.ForceUpdate);
            var clips = AssetDatabase.LoadAllAssetsAtPath(path).OfType<AnimationClip>().Where(c => !c.name.StartsWith("__")).ToDictionary(c => c.name);
            var missing = wanted.Where(w => !clips.ContainsKey(w)).ToList();
            if (missing.Count > 0) throw new InvalidDataException($"{path} has no {string.Join(", ", missing)}");

            // An animator that exists is filled anew, so that what refers to it still does.
            var animator = AssetDatabase.LoadAssetAtPath<AnimatorController>($"{Made}{model}.controller");
            if (animator == null) animator = AnimatorController.CreateAnimatorControllerAtPath($"{Made}{model}.controller");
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
            return animator;
        }

        /// <param name="mesh">The one to keep of a model that has several, or null for all.</param>
        static void Make(string model, AnimatorController animator, string prefab, string look, string mesh)
        {
            // Models look back, along -Z, so they are turned around inside what the client moves.
            var holder = new GameObject(prefab);
            var figure = (GameObject)PrefabUtility.InstantiatePrefab(AssetDatabase.LoadAssetAtPath<GameObject>($"{Models}{model}.fbx"), holder.transform);
            figure.transform.localRotation = Quaternion.Euler(0, 180, 0) * figure.transform.localRotation;
            try
            {
                var plays = figure.GetComponent<Animator>();
                plays.runtimeAnimatorController = animator;
                plays.applyRootMotion = false;
                plays.cullingMode = AnimatorCullingMode.CullCompletely;
                if (mesh != null)
                {
                    foreach (var other in figure.GetComponentsInChildren<SkinnedMeshRenderer>())
                        if (!other.name.StartsWith(mesh + "_LOD")) Object.DestroyImmediate(other.gameObject);
                    var detail = figure.GetComponent<LODGroup>();
                    var levels = detail.GetLODs();
                    for (var i = 0; i < levels.Length; i++)
                        levels[i].renderers = figure.GetComponentsInChildren<SkinnedMeshRenderer>().Where(s => s.name == $"{mesh}_LOD{i}").ToArray<Renderer>();
                    if (levels.Length != 2 || levels.Any(l => l.renderers.Length != 1)) throw new InvalidDataException($"{model} has no {mesh} near and far");
                    detail.SetLODs(levels);
                }
                var material = AssetDatabase.LoadAssetAtPath<Material>($"Assets/Srishti/Art/Materials/{look}.mat");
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
                foreach (var socket in figure.GetComponentsInChildren<Transform>().Where(t => Sockets.Contains(t.name)).ToList())
                {
                    // These bones rest as the things stand in their own file, so nothing needs turning.
                    new GameObject(socket.name.Replace("hold", "thing")).transform.SetParent(socket, false);
                }
                PrefabUtility.SaveAsPrefabAsset(holder, $"{Made}{prefab}.prefab");
            }
            finally
            {
                Object.DestroyImmediate(holder);
            }
        }
    }
}
