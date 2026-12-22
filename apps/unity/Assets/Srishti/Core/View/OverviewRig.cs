using System;
using System.Numerics;

namespace Srishti.Core.View
{
    /// <summary>
    /// The map camera: it circles a place on the ground, from near the treetops up to the whole world.
    /// Moves set where it should be; <see cref="Advance"/> glides there.
    /// </summary>
    public sealed class OverviewRig
    {
        public const float NearestMetres = 24;
        const float LowestPitch = 14, HighestPitch = 88;
        const float Clearance = 12;
        const float GlideSeconds = 0.14f;

        struct State
        {
            public float X, Z, Yaw, Pitch, Distance;
        }

        readonly float _width, _depth;
        readonly Func<float, float, float> _ground;
        State _want, _now;
        float _lift;
        bool _placed;

        /// <param name="width">Size of the map from west to east, in metres.</param>
        public OverviewRig(float width, float depth, Func<float, float, float> ground)
        {
            _width = width;
            _depth = depth;
            _ground = ground;
            WholeWorld();
            Snap();
        }

        public float FarthestMetres => Math.Max(_width, _depth) * 1.3f;
        public float Distance => _want.Distance;
        public float Yaw => _want.Yaw;
        public float FocusX => _want.X;
        public float FocusZ => _want.Z;

        /// <summary>Looks north over the whole map.</summary>
        public void WholeWorld() => _want = new State { X = _width / 2, Z = _depth * 0.46f, Yaw = 0, Pitch = 42, Distance = Math.Max(_width, _depth) * 1.05f };

        /// <summary>Goes to a place, coming closer when it is far out.</summary>
        public void CentreOn(float x, float z, float within = 160)
        {
            MoveTo(x, z);
            _want.Distance = Math.Min(_want.Distance, Math.Max(within, NearestMetres));
        }

        /// <summary>Goes to a place and sees this many metres of it, from near or far.</summary>
        public void Frame(float x, float z, float metres)
        {
            MoveTo(x, z);
            _want.Distance = Boom.Clamp(metres * 1.6f, NearestMetres, FarthestMetres);
        }

        /// <summary>Looks at another place from the same distance and angle.</summary>
        public void MoveTo(float x, float z)
        {
            _want.X = Boom.Clamp(x, 0, _width);
            _want.Z = Boom.Clamp(z, 0, _depth);
        }

        /// <summary>Moves by metres to the camera's right and ahead.</summary>
        public void Pan(float right, float ahead)
        {
            var heading = _want.Yaw * Math.PI / 180;
            float sin = (float)Math.Sin(heading), cos = (float)Math.Cos(heading);
            MoveTo(_want.X + right * cos + ahead * sin, _want.Z - right * sin + ahead * cos);
        }

        public void Turn(float yaw, float pitch)
        {
            _want.Yaw += yaw;
            _want.Pitch = Boom.Clamp(_want.Pitch + pitch, LowestPitch, HighestPitch);
        }

        /// <summary>Nearer for a factor under 1. With a place given, that place stays where it is on screen.</summary>
        public void Zoom(float factor, Vector3? towards = null)
        {
            var before = _want.Distance;
            _want.Distance = Boom.Clamp(before * factor, NearestMetres, FarthestMetres);
            if (!(towards is Vector3 place)) return;
            var share = 1 - _want.Distance / before;
            MoveTo(_want.X + (place.X - _want.X) * share, _want.Z + (place.Z - _want.Z) * share);
        }

        /// <summary>Takes over another camera's heading.</summary>
        public void Face(float yaw) => _want.Yaw = yaw;

        /// <summary>Takes over from a camera elsewhere: it circles what that looks at, from as near where it was as it may.</summary>
        /// <param name="ahead">Unit vector the camera looks along.</param>
        public void TakeOver(Vector3 eye, Vector3 ahead)
        {
            _want.Yaw = (float)(Math.Atan2(ahead.X, ahead.Z) * 180 / Math.PI);
            _want.Pitch = Boom.Clamp((float)(Math.Asin(Boom.Clamp(-ahead.Y, -1, 1)) * 180 / Math.PI), LowestPitch, HighestPitch);
            double heading = _want.Yaw * Math.PI / 180, down = _want.Pitch * Math.PI / 180;
            var way = new Vector3((float)(Math.Sin(heading) * Math.Cos(down)), -(float)Math.Sin(down), (float)(Math.Cos(heading) * Math.Cos(down)));
            var far = NearestMetres;
            var at = eye + way * far;
            while (far < FarthestMetres && at.Y > _ground(at.X, at.Z))
            {
                far += Math.Max(1, (at.Y - _ground(at.X, at.Z)) * 0.5f);
                at = eye + way * far;
            }
            MoveTo(at.X, at.Z);
            _want.Distance = Boom.Clamp(far, NearestMetres, FarthestMetres);
            Snap();
        }

        /// <summary>Stands where it should be at once.</summary>
        public void Snap()
        {
            _now = _want;
            _placed = false;
        }

        public CameraPose Advance(float seconds)
        {
            var ease = Boom.Ease(seconds, GlideSeconds);
            _now.X += (_want.X - _now.X) * ease;
            _now.Z += (_want.Z - _now.Z) * ease;
            _now.Yaw += (_want.Yaw - _now.Yaw) * ease;
            _now.Pitch += (_want.Pitch - _now.Pitch) * ease;
            // In proportion, so zooming feels even near and far.
            _now.Distance *= (float)Math.Pow(_want.Distance / _now.Distance, ease);
            // The ground under the target is rough; the camera should not shake with it.
            var ground = _ground(_now.X, _now.Z);
            _lift = _placed ? _lift + (ground - _lift) * Boom.Ease(seconds, GlideSeconds * 2) : ground;
            _placed = true;
            return Boom.Place(new Vector3(_now.X, _lift, _now.Z), _now.Yaw, _now.Pitch, _now.Distance, _ground, Clearance);
        }
    }
}
