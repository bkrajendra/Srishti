// The statics here are tables that never change and a cache of what each event type holds, which stays
// right across Play mode sessions, so there is nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Reflection;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>The look, and in time the sound, of a notice on screen.</summary>
    public enum AlertKind { Dawn, Night, Season, Achievement, Chronicle, Milestone, Loss }

    /// <summary>Something worth telling the viewer as it happens.</summary>
    public sealed class Alert
    {
        public AlertKind Kind;
        /// <summary>World-level milestones take the banner in the middle; everything else is a toast.</summary>
        public bool IsBanner;
        public string Text = "";
        /// <summary>A short heading for a banner.</summary>
        public string Title;
        /// <summary>Who or what it is about, so a click can select them.</summary>
        public long? Subject;
    }

    /// <summary>Which events and changes of the clock are announced, and how, as in the web observer (apps/web/src/ui/alerts.ts).</summary>
    public static class Alerts
    {
        /// <summary>Dawn and nightfall are told only when a day lasts at least this long, or they would come every few seconds.</summary>
        public const double LeastDaySecondsForClock = 120;

        static readonly HashSet<Type> Achievements = new()
        {
            typeof(BornEvent), typeof(MaturedEvent), typeof(PairBondedEvent), typeof(HuntedEvent), typeof(DroveOffEvent), typeof(RoleRecognisedEvent),
            typeof(StructureCompletedEvent), typeof(TamedEvent), typeof(TaughtEvent), typeof(DiscoveredEvent), typeof(InsightEvent), typeof(StudiedEvent),
        };

        static readonly HashSet<Type> Losses = new()
        {
            typeof(DiedEvent), typeof(FoughtEvent), typeof(RaidedEvent), typeof(KnowledgeLostEvent), typeof(SettlementAbandonedEvent),
            typeof(LeadershipEndedEvent), typeof(StructureRuinedEvent), typeof(FieldWentWildEvent),
        };

        static readonly Dictionary<Type, FieldInfo> EntityFields = new();

        /// <summary>The person or thing an event is mainly about, if any.</summary>
        public static long? SubjectOf(HistoryEvent e) => e switch
        {
            PairBondedEvent x => x.A,
            QuarrelledEvent x => x.A,
            HuntedEvent x => x.Hunter,
            TaughtEvent x => x.Teacher,
            LeaderElectedEvent x => x.Leader,
            LeadershipEndedEvent x => x.Leader,
            PriorityChosenEvent x => x.Leader,
            FactionLeftEvent x => x.Head,
            RitualHeldEvent x => x.Host,
            LeadershipProposedEvent x => x.Proposer,
            StoleEvent x => x.Thief,
            FoughtEvent x => x.Killed ?? x.A,
            SucceededEvent x => x.To,
            HearingHeldEvent x => x.Accused,
            SchoolFoundedEvent x => x.Teacher,
            RuleDeclaredEvent x => x.By,
            DroveOffEvent x => x.Prey,
            RaidedEvent x => x.Raiders.Count > 0 ? x.Raiders[0] : null,
            CaredEvent x => x.Carer,
            _ => EntityOf(e),
        };

        /// <summary>The <c>entity</c> that many events carry.</summary>
        static long? EntityOf(HistoryEvent e)
        {
            var type = e.GetType();
            if (!EntityFields.TryGetValue(type, out var field))
            {
                field = type.GetField("Entity", BindingFlags.Public | BindingFlags.Instance);
                if (field != null && field.FieldType != typeof(long)) field = null;
                EntityFields[type] = field;
            }
            return field == null ? null : (long)field.GetValue(e);
        }

        /// <summary>A world-level first worth stopping for, or null.</summary>
        static string MilestoneTitle(HistoryEvent e) => e switch
        {
            SettlementFoundedEvent => "A settlement is born",
            LeaderElectedEvent => "A leader is chosen",
            MarketRecognisedEvent => "A market place",
            MoneyEmergedEvent => "Money has emerged",
            DiscoveredEvent { FirstInWorld: true } => "A first for this world",
            StanceChangedEvent { Stance: Stance.Allied } => "An alliance",
            WarBeganEvent => "War",
            FederationFormedEvent => "A federation",
            GovernanceChangedEvent { Form: GovernanceForm.Hereditary } => "A ruling family",
            GovernanceChangedEvent { Form: GovernanceForm.Council } => "A council",
            PeaceMadeEvent => "Peace",
            StudiedEvent { Recovered: true } => "A lost craft recovered",
            _ => null,
        };

        /// <summary>How an event is announced, or null when it stays in the history only.</summary>
        public static Alert Classify(HistoryEvent e, string text)
        {
            if (!Narrator.IsNotable(e)) return null;
            var alert = new Alert { Text = text, Subject = SubjectOf(e) };
            if (MilestoneTitle(e) is { } title) (alert.Kind, alert.IsBanner, alert.Title) = (AlertKind.Milestone, true, title);
            else if (e is HuntedEvent { Success: false }) alert.Kind = AlertKind.Loss;
            else if (Achievements.Contains(e.GetType())) alert.Kind = AlertKind.Achievement;
            else if (Losses.Contains(e.GetType())) alert.Kind = AlertKind.Loss;
            else alert.Kind = AlertKind.Chronicle;
            return alert;
        }

        /// <summary>Real seconds a world day lasts at the present speed; infinite while paused.</summary>
        public static double RealDaySeconds(WorldStatus s)
        {
            if (s.Paused) return double.PositiveInfinity;
            if (s.MaxSpeed) return 0;
            var perSecond = s.BaseTicksPerSecond * s.Speed;
            return perSecond > 0 ? s.TicksPerDay / perSecond : double.PositiveInfinity;
        }

        /// <summary>
        /// Dawn, nightfall and a new season, from one status to the next. The first status, and one of
        /// another world or from before a rewind, tells nothing.
        /// </summary>
        public static List<Alert> FromClock(WorldStatus before, WorldStatus now)
        {
            var alerts = new List<Alert>();
            if (before == null || before.WorldId != now.WorldId || now.Tick < before.Tick) return alerts;
            if (now.Season != before.Season && now.Season != Season.Unknown && before.Season != Season.Unknown)
                alerts.Add(new Alert { Kind = AlertKind.Season, Text = $"{SeasonText(now.Season)}, year {now.Year + 1}" });
            if (now.IsDaylight != before.IsDaylight && RealDaySeconds(now) >= LeastDaySecondsForClock)
                alerts.Add(now.IsDaylight ? new Alert { Kind = AlertKind.Dawn, Text = $"Dawn, day {now.Day + 1}" } : new Alert { Kind = AlertKind.Night, Text = "Night falls" });
            return alerts;
        }

        static string SeasonText(Season season) => season switch
        {
            Season.Spring => "Spring has come",
            Season.Summer => "Summer is here",
            Season.Autumn => "Autumn sets in",
            _ => "Winter has come",
        };
    }

    /// <summary>A notice on screen, and how long it has left.</summary>
    public sealed class Notice
    {
        public Alert Alert;
        public double SecondsLeft;
        /// <summary>The pointer rests on it, so it stays.</summary>
        public bool IsHeld;
    }

    /// <summary>
    /// The toasts and banners on screen, kept from flooding it at high speed as in the web observer
    /// (apps/web/src/state/store.ts, ui/Notices.tsx, world3d/controller.ts).
    /// </summary>
    public sealed class NoticeBoard
    {
        public const double ToastSeconds = 7, BannerSeconds = 5.5;
        /// <summary>Toasts come at least this far apart; banners are rare enough to come as they will.</summary>
        public const double LeastToastGap = 0.6;
        /// <summary>A notice let go of stays at least this long longer.</summary>
        public const double LeastAfterHold = 0.8;
        public const int ToastsKept = 5, BannersWaiting = 2;
        /// <summary>The choices of how many toasts are shown at once; 0 shows none.</summary>
        public static readonly int[] ShownChoices = { 0, 3, 4, 5 };

        readonly List<Notice> _toasts = new(), _banners = new();
        double _now, _lastToast = double.NegativeInfinity;
        int _mostShown = 3;

        /// <summary>Oldest first.</summary>
        public IReadOnlyList<Notice> Toasts => _toasts;
        /// <summary>The one on screen, or null.</summary>
        public Notice Banner => _banners.Count > 0 ? _banners[0] : null;
        /// <summary>Goes up with every change, so a view knows to draw again.</summary>
        public int Version { get; private set; }

        public int MostShown
        {
            get => _mostShown;
            set
            {
                _mostShown = Math.Max(0, value);
                Trim();
            }
        }

        /// <summary>Puts a notice up, or not when a toast comes too soon after the last. True unless it was dropped, so its sound may play.</summary>
        public bool Announce(Alert alert)
        {
            if (!alert.IsBanner)
            {
                if (_now - _lastToast < LeastToastGap) return false;
                _lastToast = _now;
            }
            Version++;
            if (alert.IsBanner && _banners.Count <= BannersWaiting)
            {
                _banners.Add(new Notice { Alert = alert, SecondsLeft = BannerSeconds });
                return true;
            }
            // More waiting banners than that would hold up the news; it becomes a toast.
            _toasts.Add(new Notice { Alert = alert, SecondsLeft = ToastSeconds });
            Trim();
            return true;
        }

        /// <summary>Lets time pass for the notices on screen.</summary>
        public void Advance(double seconds)
        {
            _now += seconds;
            foreach (var toast in _toasts) Tick(toast, seconds);
            if (Banner != null) Tick(Banner, seconds);
            if (_toasts.RemoveAll(n => n.SecondsLeft <= 0) + _banners.RemoveAll(n => n.SecondsLeft <= 0) > 0) Version++;
        }

        static void Tick(Notice notice, double seconds)
        {
            if (!notice.IsHeld) notice.SecondsLeft -= seconds;
        }

        public void Hold(Notice notice, bool isHeld)
        {
            if (isHeld) notice.SecondsLeft = Math.Max(LeastAfterHold, notice.SecondsLeft);
            notice.IsHeld = isHeld;
        }

        public void Dismiss(Notice notice)
        {
            if (_toasts.Remove(notice) | _banners.Remove(notice)) Version++;
        }

        public void Clear()
        {
            _toasts.Clear();
            _banners.Clear();
            Version++;
        }

        /// <summary>Toasts beyond what is shown go for good, rather than coming back when a newer one leaves.</summary>
        void Trim()
        {
            var extra = _toasts.Count - Math.Min(_mostShown, ToastsKept);
            if (extra <= 0) return;
            _toasts.RemoveRange(0, extra);
            Version++;
        }
    }
}
