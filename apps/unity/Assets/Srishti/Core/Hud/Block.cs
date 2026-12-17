using System;
using Srishti.Core.View;

namespace Srishti.Core.Hud
{
    /// <summary>The panels that open from the rail, in its order.</summary>
    public enum PanelId { None, Overview, People, Settlements, Nature, History, Minds, Settings }

    public enum BlockKind
    {
        /// <summary>A small heading.</summary>
        Heading,
        /// <summary>An icon, a label and a value; a button when it leads somewhere.</summary>
        Row,
        /// <summary>Big numbers side by side.</summary>
        Stats,
        /// <summary>A name and what there is to say about it.</summary>
        Fact,
        /// <summary>A labelled bar from 0 to 1.</summary>
        Meter,
        /// <summary>A paragraph.</summary>
        Note,
        /// <summary>A title with a line under it; a button when it leads somewhere.</summary>
        Item,
    }

    public enum Tone { Plain, Good, Fair, Bad, Quote }

    /// <summary>Where a block leads when clicked: a panel, or something in the world.</summary>
    public readonly struct Link : IEquatable<Link>
    {
        public readonly PanelId Panel;
        public readonly Pick Pick;

        public Link(PanelId panel) => (Panel, Pick) = (panel, Pick.None);
        public Link(Pick pick) => (Panel, Pick) = (PanelId.None, pick);

        public bool IsSet => Panel != PanelId.None || !Pick.Equals(Pick.None);
        public bool Equals(Link other) => Panel == other.Panel && Pick.Equals(other.Pick);
        public override bool Equals(object other) => other is Link link && Equals(link);
        public override int GetHashCode() => HashCode.Combine(Panel, Pick);
    }

    /// <summary>One piece of a panel: what it says, not how it looks. The interface draws lists of these.</summary>
    public sealed class Block
    {
        public BlockKind Kind;
        /// <summary>A name in <see cref="IconPaths"/>.</summary>
        public string Icon;
        public string Title = "";
        public string Text = "";
        public float Share;
        public Tone Tone;
        public Link Link;
        public bool Chosen;
        public (string Name, string Value)[] Stats;

        public static Block Heading(string title) => new() { Kind = BlockKind.Heading, Title = title };
        public static Block Row(string icon, string label, string value, Link link = default) => new() { Kind = BlockKind.Row, Icon = icon, Title = label, Text = value, Link = link };
        public static Block Numbers(params (string Name, string Value)[] stats) => new() { Kind = BlockKind.Stats, Stats = stats };
        public static Block Fact(string name, string text, Link link = default) => new() { Kind = BlockKind.Fact, Title = name, Text = text, Link = link };
        public static Block Note(string text, Tone tone = Tone.Plain) => new() { Kind = BlockKind.Note, Text = text, Tone = tone };
        public static Block Item(string title, string text, Link link = default, bool chosen = false) => new() { Kind = BlockKind.Item, Title = title, Text = text, Link = link, Chosen = chosen };

        /// <summary>For something that is neither good nor bad to have much of.</summary>
        public static Block Meter(string name, float share) => new() { Kind = BlockKind.Meter, Title = name, Share = Math.Clamp(share, 0, 1) };

        /// <summary>For something that is trouble when low.</summary>
        public static Block Vital(string name, float share)
        {
            var block = Need(name, 1 - share);
            block.Share = Math.Clamp(share, 0, 1);
            return block;
        }

        /// <summary>For something that is trouble when high.</summary>
        public static Block Need(string name, float share) =>
            new() { Kind = BlockKind.Meter, Title = name, Share = Math.Clamp(share, 0, 1), Tone = share > 0.7f ? Tone.Bad : share > 0.4f ? Tone.Fair : Tone.Good };
    }
}
