using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.Animations;
using UnityEditor.SceneManagement;
using UnityEngine;

/// <summary>
/// Throwaway: imports the MPFB male like the current human (see FigureImport) and makes the scene that
/// sets the two against each other. Nothing in the client uses it.
/// </summary>
public sealed class SpikeSetup : AssetPostprocessor
{
    const string Model = "Assets/Srishti/Art/Models/Spike/HumanMPFB.fbx", Folder = "Assets/Srishti/Spike/";
    static readonly string[] Clips = { "idle", "walk" };

    void OnPreprocessModel()
    {
        if (assetPath != Model) return;
        var model = (ModelImporter)assetImporter;
        model.materialImportMode = ModelImporterMaterialImportMode.None;
        model.bakeAxisConversion = true;
        model.importCameras = model.importLights = model.importBlendShapes = model.importVisibility = false;
        model.isReadable = false;
        model.animationType = ModelImporterAnimationType.Generic;
        model.avatarSetup = ModelImporterAvatarSetup.CreateFromThisModel;
        model.optimizeGameObjects = true;
        model.skinWeights = ModelImporterSkinWeights.Standard;
        model.animationCompression = ModelImporterAnimationCompression.Optimal;
        model.animationRotationError = 0.2f;
        model.animationPositionError = 0.2f;
    }

    void OnPreprocessAnimation()
    {
        if (assetPath != Model) return;
        var model = (ModelImporter)assetImporter;
        var clips = model.defaultClipAnimations;
        foreach (var clip in clips)
        {
            clip.name = clip.name.Split('|').Last();
            clip.loopTime = true;
        }
        model.clipAnimations = clips;
    }

    [MenuItem("Srishti/Spike/Build MPFB scene")]
    public static void Build()
    {
        AssetDatabase.ImportAsset(Model, ImportAssetOptions.ForceUpdate);
        var clips = AssetDatabase.LoadAllAssetsAtPath(Model).OfType<AnimationClip>().Where(c => !c.name.StartsWith("__")).ToDictionary(c => c.name);
        foreach (var name in Clips)
            if (!clips.ContainsKey(name)) throw new InvalidDataException($"{Model} has no {name}, only {string.Join(", ", clips.Keys)}");

        var animator = AssetDatabase.LoadAssetAtPath<AnimatorController>($"{Folder}HumanMPFB.controller");
        if (animator == null) animator = AnimatorController.CreateAnimatorControllerAtPath($"{Folder}HumanMPFB.controller");
        var states = animator.layers[0].stateMachine;
        foreach (var old in states.states) states.RemoveState(old.state);
        foreach (var name in Clips)
        {
            var state = states.AddState(name);
            state.motion = clips[name];
            state.writeDefaultValues = false;
        }
        EditorUtility.SetDirty(animator);

        var holder = new GameObject("HumanMPFB");
        var figure = (GameObject)PrefabUtility.InstantiatePrefab(AssetDatabase.LoadAssetAtPath<GameObject>(Model), holder.transform);
        figure.transform.localRotation = Quaternion.Euler(0, 180, 0) * figure.transform.localRotation;
        var plays = figure.GetComponent<Animator>();
        plays.runtimeAnimatorController = animator;
        plays.applyRootMotion = false;
        plays.cullingMode = AnimatorCullingMode.CullCompletely;
        foreach (var skin in figure.GetComponentsInChildren<SkinnedMeshRenderer>())
        {
            skin.sharedMaterial = AssetDatabase.LoadAssetAtPath<Material>("Assets/Srishti/Art/Materials/Human.mat");
            skin.updateWhenOffscreen = false;
            skin.skinnedMotionVectors = false;
            skin.lightProbeUsage = UnityEngine.Rendering.LightProbeUsage.Off;
            skin.reflectionProbeUsage = UnityEngine.Rendering.ReflectionProbeUsage.Off;
            var all = skin.localBounds;
            all.Expand(all.size.magnitude * 0.6f);
            skin.localBounds = all;
        }
        var made = PrefabUtility.SaveAsPrefabAsset(holder, $"{Folder}HumanMPFB.prefab");
        Object.DestroyImmediate(holder);

        var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        var stage = new GameObject("Stage").AddComponent<SpikeStage>();
        stage.ours = AssetDatabase.LoadAssetAtPath<GameObject>("Assets/Srishti/Art/Figures/Human.prefab");
        stage.mpfb = made;
        stage.skybox = AssetDatabase.LoadAssetAtPath<Material>("Assets/Srishti/Art/Materials/Sky.mat");
        stage.profile = AssetDatabase.LoadAssetAtPath<UnityEngine.Rendering.VolumeProfile>("Assets/Settings/WorldVolumeProfile.asset");
        EditorSceneManager.SaveScene(scene, $"{Folder}MpfbSpike.unity");
        AssetDatabase.SaveAssets();
        foreach (var prefab in new[] { stage.ours, made })
            foreach (var skin in prefab.GetComponentsInChildren<SkinnedMeshRenderer>())
                Debug.Log($"SPIKE {prefab.name} {skin.name}: {skin.sharedMesh.triangles.Length / 3} triangles, {skin.sharedMesh.vertexCount} vertices, {skin.sharedMesh.bindposes.Length} bones, {UnityEngine.Profiling.Profiler.GetRuntimeMemorySizeLong(skin.sharedMesh) / 1024} KB");
    }
}
