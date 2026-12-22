using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Hud;
using Srishti.Core.Net;
using Srishti.Core.Protocol;
using Srishti.Runtime.Net;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// The forms that change the world: the monthly spend cap in the Minds panel, the population
    /// limits in Settings and the model a person thinks with on their Mind tab. They show only to a viewer
    /// the host takes changes from (<see cref="AdminDoor"/>).
    /// </summary>
    public sealed class AdminForms
    {
        /// <summary>How long the list of models is trusted, as on the web.</summary>
        const float ModelsStaleSeconds = 30;

        readonly WorldClient _client;
        readonly Flyout _flyout;
        readonly Selection _selection;
        readonly VisualElement _spend, _limits, _model;
        readonly TextField _cap, _humans, _animals;
        readonly Button _setCap, _configCap, _setLimits;
        readonly Label _spendProblem, _limitsProblem, _modelProblem;
        readonly BlockList _limitsBlocks;
        readonly DropdownField _models;
        List<ModelChoice> _choices = new();
        ModelsResponse _registry;
        HostApi _registryFrom;
        float _askModelsAt;
        bool _askingModels, _choosing;
        long _modelFor = -1;

        public AdminForms(VisualElement hud, WorldClient client, Flyout flyout, Selection selection, Action<Link> go)
        {
            (_client, _flyout, _selection) = (client, flyout, selection);
            _spend = hud.Q("spend-form");
            _cap = _spend.Q<TextField>("cap");
            _setCap = _spend.Q<Button>("set-cap");
            _configCap = _spend.Q<Button>("config-cap");
            _spendProblem = _spend.Q<Label>("spend-problem");
            _setCap.clicked += SetCap;
            _configCap.clicked += () => Send(api => api.SetSpendCap(null), _spendProblem, _setCap, _configCap, () => _cap.value = "");
            _cap.RegisterCallback<KeyDownEvent>(e => OnEnter(e, SetCap), TrickleDown.TrickleDown);

            _limits = hud.Q("limits");
            _limitsBlocks = new BlockList(_limits.Q("limits-blocks"), go);
            _humans = _limits.Q<TextField>("max-humans");
            _animals = _limits.Q<TextField>("max-animals");
            _setLimits = _limits.Q<Button>("set-limits");
            _limitsProblem = _limits.Q<Label>("limits-problem");
            _setLimits.clicked += SetLimits;
            _humans.RegisterCallback<KeyDownEvent>(e => OnEnter(e, SetLimits), TrickleDown.TrickleDown);
            _animals.RegisterCallback<KeyDownEvent>(e => OnEnter(e, SetLimits), TrickleDown.TrickleDown);

            _model = hud.Q("card-model");
            _models = _model.Q<DropdownField>("model");
            _modelProblem = _model.Q<Label>("model-problem");
            _models.RegisterValueChangedCallback(_ => Choose(_models.index));
        }

        /// <summary>Whether a person's model can be changed here, so the card need not say it as well.</summary>
        public bool CanChooseModel => _client.Admin.IsOpen && _registry != null && _client.Store.Status?.Cognition is { Enabled: true };

        public void Refresh()
        {
            var status = _client.Store.Status;
            var cognition = status?.Cognition;
            var isOpen = _client.Admin.IsOpen;
            Parts.Show(_spend, isOpen && _flyout.Open == PanelId.Minds && cognition is { Enabled: true });
            if (cognition != null)
            {
                _cap.textEdition.placeholder = cognition.MonthlyCapInr > 0 ? cognition.MonthlyCapInr.ToString("0.##") : "none";
                Parts.Show(_configCap, cognition.CapSource == "admin");
            }

            Parts.Show(_limits, isOpen && status is { MaxHumans: > 0 });
            if (status is { MaxHumans: > 0 })
            {
                _limitsBlocks.Show(Forms.Limits(status));
                _humans.textEdition.placeholder = status.MaxHumans.ToString();
                _animals.textEdition.placeholder = status.MaxAnimals.ToString();
            }
            if (_flyout.Open == PanelId.Minds || _flyout.Open == PanelId.Settings) return;
            Tell(_spendProblem, "");
            Tell(_limitsProblem, "");
        }

        /// <summary>Shows or hides the model choice under a person's Mind tab.</summary>
        public void ShowModel(bool onMindTab)
        {
            var record = _selection.Record;
            var shown = onMindTab && _client.Admin.IsOpen && record?.Human != null && _client.Store.Status?.Cognition is { Enabled: true };
            if (shown) AskModels();
            shown &= _registry != null;
            Parts.Show(_model, shown);
            if (!shown || record == null) return;
            if (record.Id != _modelFor)
            {
                _modelFor = record.Id;
                Tell(_modelProblem, "");
            }
            var labels = _choices.Select(c => c.Label).ToList();
            if (!_models.choices.SequenceEqual(labels)) _models.choices = labels;
            if (!_choosing) _models.SetValueWithoutNotify(labels[Forms.Chosen(_choices, Model(record))]);
            _models.SetEnabled(!_choosing);
        }

        static string Model(EntityRecord record) => record.Human?.Social?.Model;

        async void AskModels()
        {
            var api = _client.Api;
            if (api == null || _askingModels || api == _registryFrom && Time.unscaledTime < _askModelsAt) return;
            _askingModels = true;
            try
            {
                var registry = await api.Models();
                if (api != _client.Api) return;
                (_registry, _registryFrom) = (registry, api);
                _choices = Forms.Models(registry);
            }
            catch (HostApiException)
            {
                // A host without model minds has no list; the card then says which model in words.
            }
            finally
            {
                _askingModels = false;
                _askModelsAt = Time.unscaledTime + ModelsStaleSeconds;
            }
        }

        void Choose(int index)
        {
            var record = _selection.Record;
            if (index < 0 || index >= _choices.Count || record == null) return;
            var choice = _choices[index];
            if (!choice.IsAvailable)
            {
                Tell(_modelProblem, string.IsNullOrEmpty(choice.Reason) ? $"{choice.Id} cannot be used now." : $"{choice.Id} cannot be used now: {choice.Reason}");
                _models.SetValueWithoutNotify(_choices[Forms.Chosen(_choices, Model(record))].Label);
                return;
            }
            var person = record.Id;
            _choosing = true;
            _models.SetEnabled(false);
            Send(api => api.AssignModel(person, choice.Id), _modelProblem, null, null, () =>
            {
                // The next details show it; until then the person thinks with what was chosen.
                if (_selection.Record is { Human: { Social: { } social } } now && now.Id == person) social.Model = choice.Id;
            }, () =>
            {
                _choosing = false;
                ShowModel(Parts.Shown(_model));
            });
        }

        void SetCap()
        {
            if (!Forms.TryCap(_cap.value, out var rupees, out var problem))
            {
                Tell(_spendProblem, problem);
                return;
            }
            Send(api => api.SetSpendCap(rupees), _spendProblem, _setCap, _configCap, () => _cap.value = "");
        }

        void SetLimits()
        {
            if (!Forms.TryLimits(_humans.value, _animals.value, out var humans, out var animals, out var problem))
            {
                Tell(_limitsProblem, problem);
                return;
            }
            Send(api => api.SetPopulationLimits(humans, animals), _limitsProblem, _setLimits, null, () =>
            {
                _humans.value = "";
                _animals.value = "";
            });
        }

        internal static void Tell(Label problem, string text)
        {
            problem.text = text;
            Parts.Show(problem, !string.IsNullOrEmpty(text));
        }

        internal static void OnEnter(KeyDownEvent e, Action act)
        {
            if (e.keyCode != KeyCode.Return && e.keyCode != KeyCode.KeypadEnter) return;
            act();
            e.StopPropagation();
        }

        /// <summary>Asks the host for a change; the buttons rest until it answers, and a refusal is said under the form.</summary>
        async void Send(Func<HostApi, Awaitable<OkResponse>> act, Label problem, Button button, Button other, Action done, Action after = null)
        {
            var api = _client.Api;
            Tell(problem, "");
            if (api == null || _client.Connection.Phase != ConnectionPhase.Connected)
            {
                Tell(problem, "Not connected to the host.");
                after?.Invoke();
                return;
            }
            button?.SetEnabled(false);
            other?.SetEnabled(false);
            try
            {
                await act(api);
                done();
            }
            catch (HostApiException e)
            {
                Tell(problem, Forms.Refusal(e.Status, e.Message));
                if (e.Status == 401) _client.Admin.Refused(api);
            }
            finally
            {
                button?.SetEnabled(true);
                other?.SetEnabled(true);
                after?.Invoke();
            }
        }
    }
}
