using System;
using System.Numerics;

namespace Srishti.Core.View
{
    /// <summary>
    /// The camera down on the land: it walks at eye height, or trails someone close behind. It glides like
    /// <see cref="OverviewRig"/>.
    /// </summary>
    public sealed class GroundRig
    {
        public const float EyeHeight = 1.7f;
        const float NearestMetres = 2.5f, FarthestMetres = 30;
        const float Clearance = 0.5f;
        const float GlideSeconds = 0.12f;
        /// <summary>Height of what it looks at on someone it trails.</summary>
        const float SubjectHeight = 1.3f;
        /// <summary>The same while a panel lies over the lower half of the view: whoever it trails then stands above the middle.</summary>
        const float OverSheetHeight = 0.15f;
        /// <summary>The same for someone who lies in a shelter, and how near the camera may then come: not through its walls.</summary>
        const float LyingHeight = 0.6f, NearestToShelter = 6.5f;
        const float LookInPitch = 9;

        readonly float _width, _depth;
        readonly Func<float, float, float> _ground;
        float _x, _z, _height, _shownX, _shownZ, _yaw, _pitch, _shownYaw, _shownPitch, _distance = 6, _shownDistance = 6;
        bool _placed, _held;
        float _above, _settling, _settled, _subject = SubjectHeight;
        bool _looksIn;

        public GroundRig(float width, float depth, Func<float, float, float> ground)
        {
            _width = width;
            _depth = depth;
            _ground = ground;
        }

        public float X => _x;
        public float Z => _z;
        public float Yaw => _yaw;
        /// <summary>Trailing someone rather than walking.</summary>
        public bool Trailing { get; private set; }

        /// <summary>A panel lies over the lower half of the view.</summary>
        public bool OverSheet { get; set; }

        /// <summary>Stands at a place at once.</summary>
        public void Enter(float x, float z, float yaw)
        {
            Trailing = _looksIn = false;
            Put(x, z);
            _yaw = _shownYaw = yaw;
            _pitch = _shownPitch = 4;
            _placed = false;
            _above = 0;
            _held = false;
        }

        /// <summary>Keeps behind someone who is at this place now. Call every frame.</summary>
        public void Trail(float x, float z)
        {
            if (!Trailing) _pitch = Math.Max(_pitch, 12);
            Trailing = true;
            Put(x, z);
        }

        /// <summary>Looks this way, in at the door, at someone who lies in a shelter.</summary>
        public void LookIn(float yaw)
        {
            if (!Trailing) return;
            _looksIn = true;
            // The short way round.
            _yaw += (float)Math.IEEERemainder(yaw - _yaw, 360);
            _pitch = LookInPitch;
            _distance = Math.Max(_distance, NearestToShelter);
        }

        /// <summary>Whoever it trails is in the open again.</summary>
        public void LookOut() => _looksIn = false;

        /// <summary>Stops trailing and walks on from where the camera is.</summary>
        public void LetGo()
        {
            if (!Trailing) return;
            Trailing = _looksIn = false;
            var heading = _yaw * Math.PI / 180;
            Put(_x - (float)Math.Sin(heading) * _distance, _z - (float)Math.Cos(heading) * _distance);
            _shownX = _x;
            _shownZ = _z;
            _pitch = Boom.Clamp(_pitch, -60, 60);
        }

        /// <summary>
        /// Stands at a place some metres over the ground, until <see cref="Settle"/> lets it down.
        /// </summary>
        public void Hover(float x, float z, float yaw, float pitch, float above)
        {
            Enter(x, z, yaw);
            _pitch = _shownPitch = pitch;
            _above = above;
            _held = true;
        }

        /// <summary>Comes down gently onto its feet.</summary>
        public void Settle(float seconds)
        {
            if (!_held) return;
            _held = false;
            _settling = seconds;
            _settled = 0;
        }

        /// <summary>Metres that it still hangs over where it will stand.</summary>
        float Above(float seconds)
        {
            if (_above <= 0 || _held) return _above;
            _settled += seconds;
            if (_settled >= _settling) return _above = 0;
            var left = 1 - _settled / _settling;
            return _above * left * left * left;
        }

        public void Walk(float right, float ahead)
        {
            if (Trailing) return;
            var heading = _yaw * Math.PI / 180;
            float sin = (float)Math.Sin(heading), cos = (float)Math.Cos(heading);
            Put(_x + right * cos + ahead * sin, _z - right * sin + ahead * cos);
        }

        public void Turn(float yaw, float pitch)
        {
            _yaw += yaw;
            _pitch = Trailing ? Boom.Clamp(_pitch + pitch, -5, 75) : Boom.Clamp(_pitch + pitch, -80, 80);
        }

        public void Zoom(float factor) => _distance = Boom.Clamp(_distance * factor, _looksIn ? NearestToShelter : NearestMetres, FarthestMetres);

        void Put(float x, float z)
        {
            _x = Boom.Clamp(x, 0, _width);
            _z = Boom.Clamp(z, 0, _depth);
        }

        public CameraPose Advance(float seconds)
        {
            if (!_placed)
            {
                _shownX = _x;
                _shownZ = _z;
            }
            var ease = Boom.Ease(seconds, GlideSeconds);
            _shownX += (_x - _shownX) * ease;
            _shownZ += (_z - _shownZ) * ease;
            _shownYaw += (_yaw - _shownYaw) * ease;
            _shownPitch += (_pitch - _shownPitch) * ease;
            _shownDistance += (_distance - _shownDistance) * ease;
            _subject += ((_looksIn ? LyingHeight : OverSheet ? OverSheetHeight : SubjectHeight) - _subject) * ease;
            var ground = _ground(_shownX, _shownZ);
            _height = _placed ? _height + (ground - _height) * ease : ground;
            _placed = true;

            if (Trailing)
                return Boom.Place(new Vector3(_shownX, _height + _subject, _shownZ), _shownYaw, _shownPitch, _shownDistance, _ground, Clearance);

            var eye = new Vector3(_shownX, Math.Max(_height + EyeHeight, ground + Clearance) + Above(seconds), _shownZ);
            double heading = _shownYaw * Math.PI / 180, down = _shownPitch * Math.PI / 180;
            return new CameraPose(eye, eye + new Vector3(
                (float)(Math.Sin(heading) * Math.Cos(down)),
                -(float)Math.Sin(down),
                (float)(Math.Cos(heading) * Math.Cos(down))));
        }
    }
}
