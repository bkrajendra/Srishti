using System.Collections.Generic;

namespace Srishti.Core.Hud
{
    /// <summary>The keys and mouse moves the client answers to, as the help card lists them.</summary>
    public static class KeyHelp
    {
        public sealed class Group
        {
            public string Title;
            public readonly List<(string Keys, string Does)> Rows = new();

            public Group(string title) => Title = title;

            internal Group Add(string keys, string does)
            {
                Rows.Add((keys, does));
                return this;
            }
        }

        /// <param name="inPage">Running in a web page: it has no edge panning and is closed with its tab.</param>
        /// <param name="byTouch">A phone or tablet, which has fingers rather than keys.</param>
        /// <param name="canRun">The viewer may run the world's clock.</param>
        public static IReadOnlyList<Group> Groups(bool inPage, bool byTouch = false, bool canRun = true)
        {
            if (byTouch)
                return new[]
                {
                    new Group("On the map")
                        .Add("Drag", "Move the land")
                        .Add("Pinch", "Zoom")
                        .Add("Twist", "Turn")
                        .Add("Two fingers up", "Tilt the view")
                        .Add("Tap", "Select"),
                    new Group("On the ground")
                        .Add("Drag ", "Look around")
                        .Add("Pinch ", "Walk ahead, or zoom when following")
                        .Add("Two-finger drag", "Walk"),
                };

            var look = new Group("Look around")
                .Add("W A S D / arrows", "Move")
                .Add("Shift", "Move faster")
                .Add("Drag", "Move the land with the pointer")
                .Add("Right-drag / Alt+drag", "Turn the view")
                .Add("Wheel / two fingers", "Zoom");
            if (!inPage) look.Add("Screen edge", "Move with the pointer");
            look.Add("G", "Map or ground view")
                .Add("Home", "Whole world")
                .Add("T", "Start or stop the drone tour")
                .Add("F1", "Fly camera (Q E down, up)");

            var choose = new Group("People and places")
                .Add("Click", "Select")
                .Add("C", "Go to the selection")
                .Add("F", "Follow the selection")
                .Add("Esc", "Close a panel or clear the selection");

            var world = new Group("World and panels");
            if (canRun) world.Add("Space", "Play or pause");
            world.Add("1 to 7", "Open a panel")
                .Add("H", "Hide or show the interface")
                .Add("?", "These keys");
            if (!inPage) world.Add("Ctrl+Q", "Exit");

            return new[] { look, choose, world };
        }
    }
}
