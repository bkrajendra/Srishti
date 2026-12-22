using System;
using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.Tour;
using Srishti.Core.View;
using Srishti.Core.World;
using Srishti.Runtime.Net;
using Srishti.Runtime.World;
using Unity.Cinemachine;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Srishti.Runtime.View
{
    public enum CameraMode { Overview, Ground, Fly, Tour }

    /// <summary>
    /// Moves the camera. Over the map: WASD, arrows or the screen's edge pan, right drag turns, the wheel
    /// zooms to the pointer. On the ground: WASD walks, right drag looks, the wheel sets the distance to
    /// whoever is followed. G changes between the two, F follows the selected person or animal, C goes to
    /// the selection, Home shows the whole world, F1 is the debug fly camera, T starts and
    /// stops the drone tour. The rigs in Core decide where the camera is; Cinemachine blends between them. On a touch screen one finger drags the land, or looks
    /// around on the ground; two pinch to zoom, twist to turn, and slide to tilt the map or walk.
    /// </summary>
    [DefaultExecutionOrder(-50)]
    public sealed class CameraRig : MonoBehaviour
    {
        const float DegreesPerPixel = 0.2f;
        const float ZoomPerNotch = 0.82f;
        const float EdgePixels = 6;
        /// <summary>Farther than a click: Selection takes shorter presses as clicks.</summary>
        const float GrabPixels = 6;
        /// <summary>Share of its distance that the map camera moves in a second.</summary>
        const float PanPerSecond = 0.9f;
        const float WalkMetresPerSecond = 6;
        /// <summary>Share of the screen's shorter side that a finger may stray in a tap.</summary>
        const float TouchSlop = 0.025f;
        /// <summary>Degrees that one looks around on the ground for a finger drawn across the shorter side.</summary>
        const float DegreesPerScreen = 90;
        /// <summary>Metres walked for two fingers drawn, or pinched apart, across the shorter side.</summary>
        const float WalkPerScreen = 25;
        const float CheckViewEvery = 0.25f;
        /// <summary>A visitor comes down from this many metres, in this many seconds.</summary>
        const float ArriveFrom = 4.5f, ArriveSeconds = 2.6f;

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Selection selection;
        [SerializeField] Camera view;
        [SerializeField] Hud.Hud hud;
        [SerializeField] CinemachineBrain brain;
        [SerializeField] CinemachineCamera overviewCamera;
        [SerializeField] CinemachineCamera groundCamera;
        [SerializeField] FreeFlyCamera flyCamera;

        readonly System.Numerics.Vector3[] _corners = new System.Numerics.Vector3[4];
        OverviewRig _overview;
        GroundRig _ground;
        ViewArea? _reported;
        float _checkViewAt;
        bool _turning;
        /// <summary>Where the left button went down on the world; a drag from there pans, or turns.</summary>
        Vector2? _grabbedAt;
        bool _grabbing;
        Bed _lookedIn;
        readonly TouchGesture _touch = new();
        DroneCamera _drone;
        /// <summary>The tour is to begin, or go on, once the land is there.</summary>
        bool _tourAwaits;

        public CameraMode Mode { get; private set; }
        public Camera View => view;
        /// <summary>The camera stays with the selected person or animal.</summary>
        public bool Following { get; private set; }
        /// <summary>The selection lies as a sheet over the lower half of the view.</summary>
        public bool OverSheet { get; set; }
        public bool IsTouring => Mode == CameraMode.Tour;
        /// <summary>What the drone tour shows, while it is to be named; null otherwise.</summary>
        public Shot TourCaption => IsTouring ? _drone.Caption : null;

        void Awake()
        {
            _drone = new DroneCamera(client, landscape, view.transform);
            _tourAwaits = LaunchOptions.Tour;
        }

        void OnDestroy() => _drone.Dispose();

        void OnEnable()
        {
            landscape.Built += OnBuilt;
            selection.Changed += OnSelected;
            CinemachineCore.CameraUpdatedEvent.AddListener(KeepAboveGround);
            if (landscape.Ready) OnBuilt();
        }

        void OnDisable()
        {
            landscape.Built -= OnBuilt;
            selection.Changed -= OnSelected;
            CinemachineCore.CameraUpdatedEvent.RemoveListener(KeepAboveGround);
        }

        void OnBuilt()
        {
            float width = TileSpace.ToMetres(landscape.Heights.Width), depth = TileSpace.ToMetres(landscape.Heights.Height);
            _overview = new OverviewRig(width, depth, landscape.SurfaceAt);
            _ground = new GroundRig(width, depth, landscape.SurfaceAt);
            _reported = null;
            Following = false;
            // Another land; the tour goes on there.
            _tourAwaits |= IsTouring;
            SetMode(CameraMode.Overview);
        }

        void OnSelected()
        {
            if (!selection.IsMover) StopFollowing();
        }

        /// <summary>
        /// Puts the visitor down at a place that is worth seeing, another one each time, or over the whole
        /// world when there is none. The camera waits above it for <see cref="Land"/>.
        /// </summary>
        public void Arrive()
        {
            if (_overview == null) return;
            StopFollowing();
            var chance = unchecked((ulong)System.DateTime.UtcNow.Ticks);
            if (!(Arrivals(landscape, client.Store).Find(chance) is { } place))
            {
                WholeWorld();
                return;
            }
            _ground.Hover(place.X, place.Z, place.Yaw, place.Pitch, Comfort.LessMotion ? 0 : ArriveFrom);
            Use(CameraMode.Ground);
            Debug.Log($"Arrived at {place.X:0}, {place.Z:0} looking {place.Yaw:0}° at {place.Sight} ({place.Score:0.0})");
        }

        /// <summary>Lets a visitor who has just arrived down onto the ground.</summary>
        public void Land()
        {
            if (_tourAwaits) StartTour();
            else _ground?.Settle(ArriveSeconds);
        }

        /// <summary>The camera flies from place to place by itself until it is stopped.</summary>
        public void StartTour()
        {
            if (_overview == null || IsTouring) return;
            _tourAwaits = false;
            StopFollowing();
            selection.Select(Pick.None);
            Use(CameraMode.Tour);
        }

        /// <summary>Hands the camera back over the place that it shows.</summary>
        public void StopTour()
        {
            if (!IsTouring) return;
            var at = view.transform;
            _overview.TakeOver(ToCore(at.position), ToCore(at.forward));
            Use(CameraMode.Overview);
        }

        /// <summary>Where one can arrive in the world as it is now.</summary>
        static SpawnPoints Arrivals(LandscapeView land, WorldStore world)
        {
            var buildings = new List<Position>();
            var movers = new List<Position>();
            foreach (var entity in world.Entities.Values)
                if (entity.IsMover) movers.Add(new Position { X = entity.X, Y = entity.Y });
                else if (entity.Record.Body is StructureBody) buildings.Add(new Position { X = entity.X, Y = entity.Y });
            var clock = new SkyClock();
            clock.Follow(world.Tick, world.Status.TicksPerDay);
            var sun = SunPath.SunDirection(clock.MinuteOfDay, clock.DayOfYear);
            return new SpawnPoints(land.Grid, land.Heights, land.Seed, buildings, movers, world.Status.Population.Settlements,
                sun.Y > 0 ? sun : SunPath.MoonDirection(clock.MinuteOfDay, clock.DayOfYear));
        }

        public void SetMode(CameraMode mode)
        {
            if (_overview == null) return;
            if (mode == CameraMode.Ground && Mode != CameraMode.Ground) EnterGround();
            if (mode == CameraMode.Overview && Mode == CameraMode.Ground)
            {
                _overview.MoveTo(_ground.X, _ground.Z);
                _overview.Face(_ground.Yaw);
                _overview.CentreOn(_ground.X, _ground.Z);
                _overview.Snap();
            }
            Use(mode);
        }

        void Use(CameraMode mode)
        {
            Mode = mode;
            flyCamera.enabled = mode == CameraMode.Fly;
            brain.enabled = mode is not (CameraMode.Fly or CameraMode.Tour);
            if (mode == CameraMode.Tour) _drone.Start();
            else _drone.Stop();
            overviewCamera.Priority = mode == CameraMode.Overview ? 10 : 0;
            groundCamera.Priority = mode == CameraMode.Ground ? 10 : 0;
        }

        void EnterGround()
        {
            Following |= selection.IsMover;
            _lookedIn = null;
            var yaw = Mode == CameraMode.Fly ? view.transform.eulerAngles.y : _overview.Yaw;
            if (Following && selection.TryPlace(out var feet, out _)) _ground.Enter(feet.x, feet.z, yaw);
            else _ground.Enter(_overview.FocusX, _overview.FocusZ, yaw);
        }

        /// <summary>Follows the selected person or animal from close by.</summary>
        public void Follow()
        {
            if (!selection.IsMover) return;
            Following = true;
            SetMode(CameraMode.Ground);
        }

        public void StopFollowing()
        {
            Following = false;
            _lookedIn = null;
            _ground?.LetGo();
        }

        /// <summary>Goes to the selection.</summary>
        public void Centre()
        {
            if (_overview == null || !selection.TryPlace(out var feet, out _)) return;
            if (Mode == CameraMode.Ground && selection.IsMover)
            {
                Follow();
                return;
            }
            SetMode(CameraMode.Overview);
            // A settlement is shown with all its land.
            if (selection.Settlement is { } s) _overview.Frame(feet.x, feet.z, TileSpace.ToMetres(2 * s.Radius + 6));
            else _overview.CentreOn(feet.x, feet.z);
        }

        /// <summary>Looks at a place from above, as from the map.</summary>
        public void LookAt(float x, float z)
        {
            if (_overview == null) return;
            StopFollowing();
            SetMode(CameraMode.Overview);
            _overview.MoveTo(x, z);
        }

        /// <summary>Nearer for a factor under 1.</summary>
        public void ZoomBy(float factor)
        {
            if (_overview == null) return;
            if (Mode == CameraMode.Ground) _ground.Zoom(factor);
            else
            {
                SetMode(CameraMode.Overview);
                _overview.Zoom(factor);
            }
        }

        public void WholeWorld()
        {
            if (_overview == null) return;
            StopFollowing();
            SetMode(CameraMode.Overview);
            _overview.WholeWorld();
        }

        void Update()
        {
            if (_overview == null) return;
            var dt = Time.unscaledDeltaTime;
            if (!hud.TakesKeys && Keyboard.current is { } keys) ReadKeys(keys);
            if (Mode == CameraMode.Fly)
            {
                ReportView();
                return;
            }
            if (Mode == CameraMode.Tour)
            {
                _drone.Advance(dt);
                ReportView();
                return;
            }
            Move(dt);
            if (Following)
            {
                if (selection.TryPlace(out var feet, out _))
                {
                    if (Mode == CameraMode.Ground)
                    {
                        _ground.Trail(feet.x, feet.z);
                        LookIn();
                    }
                    else _overview.MoveTo(feet.x, feet.z);
                }
                else StopFollowing();
            }
            _ground.OverSheet = OverSheet;
            if (Mode == CameraMode.Ground) Put(groundCamera, _ground.Advance(dt));
            else Put(overviewCamera, _overview.Advance(dt));
            ReportView();
        }

        /// <summary>Goes round to the door when the one who is followed has lain down in a shelter.</summary>
        void LookIn()
        {
            var bed = client.Tracks.LiesIn(selection.Current.Id);
            if (bed == _lookedIn) return;
            _lookedIn = bed;
            if (bed != null) _ground.LookIn(bed.LookIn);
            else _ground.LookOut();
        }

        void ReadKeys(Keyboard keys)
        {
            if (keys.tKey.wasPressedThisFrame)
            {
                if (IsTouring) StopTour();
                else StartTour();
            }
            if (IsTouring) return;
            if (keys.f1Key.wasPressedThisFrame) SetMode(Mode == CameraMode.Fly ? CameraMode.Overview : CameraMode.Fly);
            if (keys.homeKey.wasPressedThisFrame) WholeWorld();
            if (Mode == CameraMode.Fly) return;
            if (keys.gKey.wasPressedThisFrame) SetMode(Mode == CameraMode.Ground ? CameraMode.Overview : CameraMode.Ground);
            if (keys.cKey.wasPressedThisFrame) Centre();
            if (keys.fKey.wasPressedThisFrame)
            {
                if (Following) StopFollowing();
                else Follow();
            }
        }

        void Move(float dt)
        {
            var move = Vector2.zero;
            if (!hud.TakesKeys && Keyboard.current is { } keys)
            {
                float Axis(Key plus, Key plus2, Key minus, Key minus2) =>
                    (keys[plus].isPressed || keys[plus2].isPressed ? 1 : 0) - (keys[minus].isPressed || keys[minus2].isPressed ? 1 : 0);
                move = new Vector2(Axis(Key.D, Key.RightArrow, Key.A, Key.LeftArrow), Axis(Key.W, Key.UpArrow, Key.S, Key.DownArrow));
                if (keys.shiftKey.isPressed) move *= 3;
            }
            ReadTouch();
            if (!Fingers.SpeakForMouse && Mouse.current is { } mouse)
            {
                var at = mouse.position.ReadValue();
                var inside = at.x >= 0 && at.y >= 0 && at.x < Screen.width && at.y < Screen.height;
                var onWorld = inside && !hud.Covers(at);
                // A drag that began outside the window isn't meant for the world.
                _turning = mouse.rightButton.isPressed && (_turning || onWorld && mouse.rightButton.wasPressedThisFrame);
                // A trackpad has no handy right button: a left drag grabs the land, and with Alt
                // (Option) or in the ground view it turns.
                if (mouse.leftButton.wasPressedThisFrame) (_grabbedAt, _grabbing) = (onWorld ? at : null, false);
                if (!mouse.leftButton.isPressed) (_grabbedAt, _grabbing) = (null, false);
                if (_grabbedAt is { } from && !_grabbing && (at - from).magnitude > GrabPixels) _grabbing = true;
                var turnsByLeft = _grabbing && (Mode == CameraMode.Ground || Keyboard.current is { altKey: { isPressed: true } });
                if (_turning || turnsByLeft)
                {
                    var by = mouse.delta.ReadValue() * DegreesPerPixel;
                    if (Mode == CameraMode.Ground) _ground.Turn(by.x, -by.y);
                    else _overview.Turn(by.x, -by.y);
                }
                else if (_grabbing)
                {
                    DragLand(mouse.delta.ReadValue());
                }
                // A pointer that has left a web page stays at its edge for the program, which would pan on and on.
                else if (inside && !WebPage.IsOne && Application.isFocused && Mode == CameraMode.Overview && move == Vector2.zero)
                    move = new Vector2(
                        at.x < EdgePixels ? -1 : at.x >= Screen.width - EdgePixels ? 1 : 0,
                        at.y < EdgePixels ? -1 : at.y >= Screen.height - EdgePixels ? 1 : 0);

                var notches = Mathf.Clamp(mouse.scroll.ReadValue().y, -3, 3);
                if (onWorld && notches != 0)
                {
                    var factor = Mathf.Pow(ZoomPerNotch, notches);
                    if (Mode == CameraMode.Ground) _ground.Zoom(factor);
                    // Whoever is followed stays in the middle.
                    else if (!Following && Physics.Raycast(view.ScreenPointToRay(at), out var hit, view.farClipPlane)) _overview.Zoom(factor, ToCore(hit.point));
                    else _overview.Zoom(factor);
                }
            }
            else (_grabbedAt, _grabbing, _turning) = (null, false, false);
            if (move == Vector2.zero) return;
            StopFollowing();
            move *= dt * (Mode == CameraMode.Ground ? WalkMetresPerSecond : PanPerSecond * _overview.Distance);
            if (Mode == CameraMode.Ground) _ground.Walk(move.x, move.y);
            else _overview.Pan(move.x, move.y);
        }

        /// <summary>The land follows the pointer: metres per pixel at the distance looked at.</summary>
        void DragLand(Vector2 pixels)
        {
            if (pixels == Vector2.zero) return;
            var metresPerPixel = 2 * _overview.Distance * Mathf.Tan(view.fieldOfView * 0.5f * Mathf.Deg2Rad) / Mathf.Max(1, view.pixelHeight);
            StopFollowing();
            _overview.Pan(-pixels.x * metresPerPixel, -pixels.y * metresPerPixel);
        }

        void ReadTouch()
        {
            var fingers = Fingers.Read();
            float side = Mathf.Max(1, Mathf.Min(Screen.width, Screen.height));
            _touch.Read(fingers, side * TouchSlop, at => !hud.Covers(new Vector2(at.X, at.Y)));
            if (_touch.Tap is { } tap) selection.Click(new Vector2(tap.X, tap.Y), byFinger: true);

            Vector2 drag = new(_touch.Drag.X, _touch.Drag.Y), slide = new(_touch.Slide.X, _touch.Slide.Y);
            var degrees = DegreesPerScreen / side;
            if (Mode == CameraMode.Ground)
            {
                // The view is held by the finger, so it goes the other way.
                _ground.Turn(-drag.x * degrees, drag.y * degrees);
                if (_ground.Trailing) _ground.Zoom(1 / _touch.Spread);
                else _ground.Walk(-slide.x / side * WalkPerScreen, (-slide.y / side + Mathf.Log(_touch.Spread)) * WalkPerScreen);
                return;
            }
            DragLand(drag);
            _overview.Turn(-_touch.Twist, -slide.y * degrees);
            if (_touch.Spread == 1) return;
            var middle = new Vector2(_touch.Middle.X, _touch.Middle.Y);
            if (!Following && Physics.Raycast(view.ScreenPointToRay(middle), out var hit, view.farClipPlane)) _overview.Zoom(1 / _touch.Spread, ToCore(hit.point));
            else _overview.Zoom(1 / _touch.Spread);
        }

        static void Put(CinemachineCamera to, in CameraPose pose)
        {
            var eye = ToUnity(pose.Eye);
            to.transform.SetPositionAndRotation(eye, Quaternion.LookRotation(ToUnity(pose.LookAt) - eye));
        }

        /// <summary>A blend between two cameras goes in a straight line, which may lead through a hill.</summary>
        void KeepAboveGround(CinemachineBrain updated)
        {
            if (updated != brain || !brain.IsBlending || landscape.Heights == null) return;
            var p = view.transform.position;
            view.transform.position = new Vector3(p.x, Mathf.Max(p.y, landscape.SurfaceAt(p.x, p.z) + 1), p.z);
        }

        /// <summary>Tells the host which part of the map is in view, so it sends only the movement there.</summary>
        void ReportView()
        {
            if (Time.unscaledTime < _checkViewAt) return;
            _checkViewAt = Time.unscaledTime + CheckViewEvery;
            for (var i = 0; i < 4; i++) _corners[i] = ToCore(view.ViewportPointToRay(new Vector3(i & 1, i >> 1)).direction);
            var heights = landscape.Heights;
            var area = ViewArea.Of(ToCore(view.transform.position), _corners, heights.Lowest, heights.Width, heights.Height);
            if (_reported is { } before && !area.DiffersFrom(before)) return;
            _reported = area;
            _drone.Known = area;
            client.SetView(area);
        }

        static System.Numerics.Vector3 ToCore(Vector3 v) => new(v.x, v.y, v.z);
        static Vector3 ToUnity(System.Numerics.Vector3 v) => new(v.X, v.Y, v.Z);
    }
}
