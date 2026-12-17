using System;
using System.Collections.Generic;
using Srishti.Core.Hud;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// Draws a list of <see cref="Block"/>s. What is on screen is filled in again rather than replaced, so
    /// a click is not lost when news arrives between press and release.
    /// </summary>
    public sealed class BlockList
    {
        sealed class Slot
        {
            public BlockKind Kind;
            public bool IsButton;
            public int Stats;
            public VisualElement Root;
            public Link Link;
            public Action<Block> Fill;
        }

        static readonly Tone[] Tones = { Tone.Good, Tone.Fair, Tone.Bad, Tone.Quote };

        readonly VisualElement _into;
        readonly Action<Link> _go;
        readonly List<Slot> _slots = new();

        /// <param name="go">Called when something that leads somewhere is clicked.</param>
        public BlockList(VisualElement into, Action<Link> go) => (_into, _go) = (into, go);

        public void Show(IReadOnlyList<Block> blocks)
        {
            for (var i = 0; i < blocks.Count; i++)
            {
                var block = blocks[i];
                if (i == _slots.Count || !Fits(_slots[i], block))
                {
                    var slot = Make(block);
                    if (i < _slots.Count)
                    {
                        _into.RemoveAt(i);
                        _slots[i] = slot;
                    }
                    else _slots.Add(slot);
                    _into.Insert(i, slot.Root);
                }
                _slots[i].Link = block.Link;
                _slots[i].Fill(block);
            }
            for (var i = _slots.Count - 1; i >= blocks.Count; i--)
            {
                _into.RemoveAt(i);
                _slots.RemoveAt(i);
            }
        }

        static bool Fits(Slot slot, Block block) => slot.Kind == block.Kind && slot.IsButton == block.Link.IsSet && slot.Stats == (block.Stats?.Length ?? 0);

        Slot Make(Block block)
        {
            var slot = new Slot { Kind = block.Kind, IsButton = block.Link.IsSet, Stats = block.Stats?.Length ?? 0 };
            var root = slot.Root = slot.IsButton ? new Button(() => _go(slot.Link)) { focusable = false } : new VisualElement();
            root.AddToClassList(block.Kind switch
            {
                BlockKind.Heading => "block-heading",
                BlockKind.Row => "block-row",
                BlockKind.Stats => "block-stats",
                BlockKind.Fact => "block-fact",
                BlockKind.Meter => "meter",
                BlockKind.Note => "block-note",
                _ => "block-item",
            });
            if (slot.IsButton) root.AddToClassList("leads");
            switch (block.Kind)
            {
                case BlockKind.Heading:
                {
                    var title = Parts.Text(root, "heading");
                    slot.Fill = b => title.text = b.Title;
                    break;
                }
                case BlockKind.Row:
                {
                    var icon = new Icon();
                    root.Add(icon);
                    Label title = Parts.Text(root, "block-name"), value = Parts.Text(root, "block-value");
                    if (slot.IsButton) root.Add(new Icon("chevron"));
                    slot.Fill = b => (icon.Glyph, title.text, value.text) = (b.Icon, b.Title, b.Text);
                    break;
                }
                case BlockKind.Stats:
                {
                    var cells = new (Label Value, Label Name)[block.Stats!.Length];
                    for (var i = 0; i < cells.Length; i++)
                    {
                        var cell = Parts.Box(root, "stat");
                        cells[i] = (Parts.Text(cell, "stat-value"), Parts.Text(cell, "stat-name"));
                    }
                    slot.Fill = b =>
                    {
                        for (var i = 0; i < cells.Length; i++) (cells[i].Name.text, cells[i].Value.text) = b.Stats[i];
                    };
                    break;
                }
                case BlockKind.Meter:
                {
                    var name = Parts.Text(root, "row-name");
                    var fill = Parts.Box(Parts.Box(root, "meter-track"), "meter-fill");
                    var value = Parts.Text(root, "meter-value");
                    slot.Fill = b =>
                    {
                        name.text = b.Title;
                        value.text = HudText.Percent(b.Share);
                        fill.style.width = Length.Percent(b.Share * 100);
                        ShowTone(fill, b.Tone);
                    };
                    break;
                }
                case BlockKind.Note:
                {
                    var text = Parts.Text(root, "note");
                    slot.Fill = b =>
                    {
                        text.text = b.Text;
                        ShowTone(text, b.Tone);
                    };
                    break;
                }
                case BlockKind.Fact:
                case BlockKind.Item:
                {
                    var isFact = block.Kind == BlockKind.Fact;
                    Label title = Parts.Text(root, isFact ? "row-name" : "item-title"), text = Parts.Text(root, isFact ? "row-text" : "item-text");
                    slot.Fill = b =>
                    {
                        (title.text, text.text) = (b.Title, b.Text);
                        Parts.Show(text, b.Text.Length > 0);
                        root.EnableInClassList("chosen", b.Chosen);
                        ShowTone(text, b.Tone);
                    };
                    break;
                }
            }
            return slot;
        }

        static void ShowTone(VisualElement element, Tone tone)
        {
            foreach (var t in Tones) element.EnableInClassList(Class(t), t == tone);
        }

        static string Class(Tone tone) => tone switch { Tone.Good => "good", Tone.Fair => "fair", Tone.Bad => "bad", _ => "quote" };
    }

    /// <summary>Small help for building interface parts in code.</summary>
    static class Parts
    {
        public static VisualElement Box(VisualElement into, string style)
        {
            var box = new VisualElement();
            box.AddToClassList(style);
            into.Add(box);
            return box;
        }

        public static Label Text(VisualElement into, string style, string text = "")
        {
            // People's names and reasons are shown as they are, never as markup.
            var label = new Label(text) { enableRichText = false };
            label.AddToClassList(style);
            into.Add(label);
            return label;
        }

        public static Button Pill(VisualElement into, string text, Action click)
        {
            var button = new Button(click) { text = text, focusable = false };
            button.AddToClassList("pill");
            into.Add(button);
            return button;
        }

        public static bool Shown(VisualElement element) => !element.ClassListContains("hidden");
        public static void Show(VisualElement element, bool visible) => element.EnableInClassList("hidden", !visible);
    }
}
