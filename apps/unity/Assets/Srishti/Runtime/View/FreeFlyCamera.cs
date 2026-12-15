using Srishti.Core.Landscape;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Debug camera until phase 3: WASD to fly, E and Q for up and down, right mouse button to look,
    /// wheel for speed, Shift for four times as fast.
    /// </summary>
    [RequireComponent(typeof(Camera))]
    public sealed class FreeFlyCamera : MonoBehaviour
    {
        const float DegreesPerPixel = 0.12f;
        const float Clearance = 1.7f;

        [SerializeField] LandscapeView landscape;
        [SerializeField] float metresPerSecond = 60;

        void OnEnable() => landscape.Built += Overlook;
        void OnDisable() => landscape.Built -= Overlook;

        /// <summary>Looks across the whole map from its south side.</summary>
        void Overlook()
        {
            float width = TileSpace.ToMetres(landscape.Heights.Width), depth = TileSpace.ToMetres(landscape.Heights.Height);
            transform.position = new Vector3(width / 2, landscape.Heights.Highest + depth * 0.35f, -depth * 0.3f);
            transform.LookAt(new Vector3(width / 2, 0, depth * 0.45f));
        }

        void Update()
        {
            if (Mouse.current is { } mouse)
            {
                metresPerSecond = Mathf.Clamp(metresPerSecond * Mathf.Pow(1.2f, Mathf.Clamp(mouse.scroll.ReadValue().y, -1, 1)), 2, 1000);
                if (mouse.rightButton.isPressed)
                {
                    var moved = mouse.delta.ReadValue() * DegreesPerPixel;
                    var angles = transform.eulerAngles;
                    var pitch = Mathf.Clamp(Mathf.DeltaAngle(0, angles.x) - moved.y, -89, 89);
                    transform.rotation = Quaternion.Euler(pitch, angles.y + moved.x, 0);
                }
            }
            if (Keyboard.current is { } keys)
            {
                float Axis(Key plus, Key minus) => (keys[plus].isPressed ? 1 : 0) - (keys[minus].isPressed ? 1 : 0);
                var move = transform.rotation * new Vector3(Axis(Key.D, Key.A), 0, Axis(Key.W, Key.S)) + Vector3.up * Axis(Key.E, Key.Q);
                var speed = metresPerSecond * (keys.shiftKey.isPressed ? 4 : 1);
                transform.position += Vector3.ClampMagnitude(move, 1) * (speed * Time.unscaledDeltaTime);
            }
            if (landscape.Heights is { } heights)
            {
                var p = transform.position;
                var ground = heights.At(TileSpace.ToTiles(p.x), TileSpace.ToTiles(p.z));
                transform.position = new Vector3(p.x, Mathf.Max(p.y, ground + Clearance), p.z);
            }
        }
    }
}
