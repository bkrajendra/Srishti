using System;
using Srishti.Core.Landscape;
using UnityEngine;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Plain placeholder ground until the real materials of phase 4: the web map's colours with a little
    /// seeded grain, made in code.
    /// </summary>
    static class GroundTextures
    {
        const int Size = 128;

        public static TerrainLayer[] CreateLayers()
        {
            var layers = new TerrainLayer[GroundCover.LayerCount];
            foreach (GroundLayer layer in Enum.GetValues(typeof(GroundLayer)))
            {
                var (colour, grain, metres) = Look(layer);
                // The terrain shader reads smoothness from the texture's alpha.
                colour.a = layer == GroundLayer.Snow ? 0.3f : 0.04f;
                layers[(int)layer] = new TerrainLayer
                {
                    name = layer.ToString(),
                    diffuseTexture = Grain(layer, colour, grain),
                    tileSize = new Vector2(metres, metres),
                    metallic = 0,
                };
            }
            return layers;
        }

        public static void Destroy(TerrainLayer[] layers)
        {
            foreach (var layer in layers)
            {
                UnityEngine.Object.Destroy(layer.diffuseTexture);
                UnityEngine.Object.Destroy(layer);
            }
        }

        static (Color, float, float) Look(GroundLayer layer) => layer switch
        {
            GroundLayer.ForestFloor => (new Color(0.24f, 0.42f, 0.22f), 0.22f, 14),
            GroundLayer.Rock => (new Color(0.55f, 0.53f, 0.5f), 0.2f, 18),
            GroundLayer.Clay => (new Color(0.66f, 0.45f, 0.3f), 0.1f, 9),
            GroundLayer.Hill => (new Color(0.58f, 0.56f, 0.38f), 0.16f, 16),
            GroundLayer.Mountain => (new Color(0.48f, 0.46f, 0.45f), 0.24f, 24),
            GroundLayer.WaterBed => (new Color(0.4f, 0.37f, 0.28f), 0.12f, 10),
            GroundLayer.Snow => (new Color(0.93f, 0.94f, 0.96f), 0.04f, 20),
            _ => (new Color(0.47f, 0.62f, 0.3f), 0.14f, 12),
        };

        static Texture2D Grain(GroundLayer layer, Color colour, float strength)
        {
            var noise = new SeededNoise(0, 100 + (uint)layer);
            var pixels = new Color32[Size * Size];
            for (var y = 0; y < Size; y++)
                for (var x = 0; x < Size; x++)
                {
                    // Blend with copies one period away, so the texture repeats without a seam.
                    float u = x / (float)Size, v = y / (float)Size;
                    float At(float a, float b) => noise.Fractal(a * 8, b * 8, 4);
                    var n = Mathf.Lerp(Mathf.Lerp(At(u, v), At(u - 1, v), u), Mathf.Lerp(At(u, v - 1), At(u - 1, v - 1), u), v);
                    var c = colour * (1 + n * 2 * strength);
                    c.a = colour.a;
                    pixels[y * Size + x] = c;
                }
            var texture = new Texture2D(Size, Size, TextureFormat.RGBA32, true) { name = layer.ToString(), wrapMode = TextureWrapMode.Repeat, anisoLevel = 4 };
            texture.SetPixels32(pixels);
            texture.Apply(true, true);
            return texture;
        }
    }
}
