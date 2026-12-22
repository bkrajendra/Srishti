using System;

namespace Srishti.Core.Hud
{
    /// <summary>
    /// How the interface fits a screen. It is drawn 1080 units high for a computer's screen; on a phone that
    /// would be too small to read or to hit with a finger, so there it is drawn larger and laid out anew.
    /// </summary>
    public readonly struct ScreenFit : IEquatable<ScreenFit>
    {
        public const float FullHeight = 1080;
        /// <summary>Under this many units across, the panels don't fit side by side.</summary>
        const float LeastWide = 900;
        /// <summary>Under this many units high, the map and the selection don't fit one above the other.</summary>
        const float LeastHigh = 700;
        /// <summary>Size of a unit, in the page's pixels, that fingers and eyes manage.</summary>
        const float TouchUnit = 0.86f;

        /// <summary>How much larger than on a computer's screen.</summary>
        public readonly float Scale;
        /// <summary>One narrow column: a phone or tablet held upright, or a narrow window.</summary>
        public readonly bool IsUpright;
        /// <summary>A phone held across.</summary>
        public readonly bool IsLow;

        ScreenFit(float scale, bool isUpright, bool isLow)
        {
            Scale = scale;
            IsUpright = isUpright;
            IsLow = isLow;
        }

        /// <param name="width">In the page's pixels, which are about the same size to the eye on every device.</param>
        public static ScreenFit Of(float width, float height, bool byTouch)
        {
            if (width < 1 || height < 1) return new ScreenFit(1, false, false);
            var across = FullHeight * width / height;
            if (!byTouch) return new ScreenFit(1, across < LeastWide, false);
            if (width < height)
            {
                var wanted = Clamp(width / TouchUnit, 460, LeastWide - 1);
                return new ScreenFit(across / wanted, true, false);
            }
            var high = Clamp(height / TouchUnit, 560, FullHeight);
            return new ScreenFit(FullHeight / high, across * high / FullHeight < LeastWide, high < LeastHigh);
        }

        static float Clamp(float v, float min, float max) => v < min ? min : v > max ? max : v;

        public bool Equals(ScreenFit other) => Scale == other.Scale && IsUpright == other.IsUpright && IsLow == other.IsLow;
        public override bool Equals(object other) => other is ScreenFit fit && Equals(fit);
        public override int GetHashCode() => (Scale, IsUpright, IsLow).GetHashCode();
    }
}
