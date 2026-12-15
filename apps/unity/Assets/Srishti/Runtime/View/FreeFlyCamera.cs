using Srishti.Core.Landscape;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Debug camera, on while <see cref="CameraRig"/> says so: the mouse looks, WASD flies, E and Q go up and
    /// down, the wheel sets the speed and Shift is four times as fast. It holds the pointer while it is on.
    /// </summary>
    [RequireComponent(typeof(Camera))]
    public sealed class FreeFlyCamera : MonoBehaviour
    {
        const float DegreesPerPixel = 0.12f;
        const float Clearance = 1.7f;

        [SerializeField] LandscapeView landscape;
        [SerializeField] float metresPerSecond = 60;

        void OnEnable() => Cursor.lockState = CursorLockMode.Locked;
        void OnDisable() => Cursor.lockState = CursorLockMode.None;

        void Update()
        {
            if (Mouse.current is { } mouse)
            {
                metresPerSecond = Mathf.Clamp(metresPerSecond * Mathf.Pow(1.2f, Mathf.Clamp(mouse.scroll.ReadValue().y, -1, 1)), 2, 1000);
                var moved = mouse.delta.ReadValue() * DegreesPerPixel;
                var angles = transform.eulerAngles;
                var pitch = Mathf.Clamp(Mathf.DeltaAngle(0, angles.x) - moved.y, -89, 89);
                transform.rotation = Quaternion.Euler(pitch, angles.y + moved.x, 0);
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
