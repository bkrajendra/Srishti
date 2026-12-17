namespace Srishti.Core.Hud
{
    /// <summary>
    /// Whether the viewer is at the panels (awake), only watching the world (asleep: the panels around it
    /// fade) or somewhere else (away: all of them fade). Any movement wakes it.
    /// </summary>
    public sealed class Presence
    {
        public enum State { Awake, Asleep, Away }

        double _lastActive;

        public State Now { get; private set; } = State.Awake;

        /// <param name="isActive">The pointer moved or something was pressed since the last call.</param>
        /// <param name="isHere">The pointer is over the window and the window is in front.</param>
        /// <returns>Whether it changed.</returns>
        public bool Advance(double seconds, bool isActive, bool isHere, bool autoHide, double idleSeconds)
        {
            if (isActive || !autoHide) _lastActive = seconds;
            var next = !autoHide ? State.Awake
                : !isHere ? State.Away
                : isActive ? State.Awake
                // Coming back without a movement wakes nothing.
                : Now != State.Away && seconds - _lastActive >= idleSeconds ? State.Asleep
                : Now;
            if (next == Now) return false;
            Now = next;
            return true;
        }
    }
}
