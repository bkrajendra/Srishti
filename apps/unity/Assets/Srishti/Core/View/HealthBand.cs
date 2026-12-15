namespace Srishti.Core.View
{
    /// <summary>How someone is doing, for colours.</summary>
    public enum HealthBand { Poor, Weak, Well }

    public static class HealthBands
    {
        /// <summary>Poor under 30 %, weak under 60 %.</summary>
        public static HealthBand Of(float health) => health >= 0.6f ? HealthBand.Well : health >= 0.3f ? HealthBand.Weak : HealthBand.Poor;
    }
}
