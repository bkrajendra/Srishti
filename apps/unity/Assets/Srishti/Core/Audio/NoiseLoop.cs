using System;

namespace Srishti.Core.Audio
{
    /// <summary>
    /// Stand-in wind and running water, made from filtered noise while no recorded file exists for
    /// those slots. Each is a stereo loop whose end runs into its start without a click.
    /// </summary>
    public static class NoiseLoop
    {
        public const int SampleRate = 24000;
        public const float Seconds = 16;

        /// <summary>Interleaved stereo samples, at most about 0.5 loud.</summary>
        public static float[] Make(AmbienceSlot slot, int seed, int sampleRate = SampleRate, float seconds = Seconds)
        {
            var length = (int)(sampleRate * seconds);
            var fade = sampleRate; // a second of overlap at the seam
            var left = new float[length + fade];
            var right = new float[length + fade];
            var random = new Random(seed);
            switch (slot)
            {
                case AmbienceSlot.Wind:
                    Wind(left, random, sampleRate, seconds, 0);
                    Wind(right, random, sampleRate, seconds, 1.3);
                    break;
                case AmbienceSlot.Water:
                    Water(left, random, sampleRate);
                    Water(right, random, sampleRate);
                    break;
                default:
                    throw new ArgumentException($"No made-up sound for {slot}.", nameof(slot));
            }
            var output = new float[length * 2];
            for (var i = 0; i < length; i++)
            {
                float l = left[i], r = right[i];
                if (i < fade)
                {
                    // The start is blended with what came after the end, so the loop is continuous.
                    var t = i / (float)fade;
                    l = l * t + left[length + i] * (1 - t);
                    r = r * t + right[length + i] * (1 - t);
                }
                output[2 * i] = l;
                output[2 * i + 1] = r;
            }
            Normalise(output, 0.5f);
            return output;
        }

        /// <summary>Rumble and a breathy rush, rising and falling in gusts that repeat with the loop.</summary>
        static void Wind(float[] samples, Random random, int rate, float seconds, double phase)
        {
            double low = 0, band = 0;
            for (var i = 0; i < samples.Length; i++)
            {
                var time = i / (double)rate;
                var turn = 2 * Math.PI * time / seconds;
                var gust = 0.55 + 0.25 * Math.Sin(turn + phase) + 0.15 * Math.Sin(2 * turn + 0.7 + phase) + 0.08 * Math.Sin(5 * turn + 2.1 + phase);
                var white = random.NextDouble() * 2 - 1;
                // Leaky brown noise for the body.
                low = 0.995 * low + 0.02 * white;
                // A lowpass whose opening follows the gust: stronger wind, brighter rush.
                var open = 0.01 + 0.05 * gust * gust;
                band += open * (white - band);
                samples[i] = (float)((0.6 * low + 1.4 * band) * (0.35 + 0.65 * gust));
            }
        }

        /// <summary>A stream: bright noise in a band, babbling with quick random swells.</summary>
        static void Water(float[] samples, Random random, int rate)
        {
            double lowCut = 0, highCut = 0, babble = 0, target = 0.5;
            var change = rate / 14;
            for (var i = 0; i < samples.Length; i++)
            {
                if (i % change == 0) target = 0.3 + 0.7 * random.NextDouble();
                babble += 0.002 * (target - babble);
                var white = random.NextDouble() * 2 - 1;
                lowCut += 0.08 * (white - lowCut);
                var high = white - lowCut; // above about 300 Hz
                highCut += 0.45 * (high - highCut); // below about 3 kHz
                samples[i] = (float)(highCut * (0.4 + 0.6 * babble));
            }
        }

        static void Normalise(float[] samples, float peak)
        {
            var most = 0f;
            foreach (var s in samples) most = Math.Max(most, Math.Abs(s));
            if (most <= 0) return;
            var scale = peak / most;
            for (var i = 0; i < samples.Length; i++) samples[i] *= scale;
        }
    }
}
