package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.audio.ActiveOutputState
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputProfile
import com.vanwaaij.dunlin.domain.usesGain
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.feedback.UserAction
import com.vanwaaij.dunlin.ui.feedback.reportFailure
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * The equalizer screen's whole behaviour: which profile is being edited, what the graph
 * shows, and every edit — with the writes to the core coalesced.
 *
 * **Coalescing, and why it is a conflated channel.** A drag produces a new curve on every
 * touch event, which is faster than a frame. The desktop sends the whole equalizer on every
 * drag step and that is fine there (`Equalizer::retune` rebuilds coefficients and keeps the
 * filters' running state, so there is no click and no reopen) — but on a phone each step is
 * also an FFI hop and a settings file write. So: the state moves immediately, and the write
 * goes into a [Channel.CONFLATED] whose single consumer writes at most one settings record
 * per [FRAME_MS]. Conflated and not buffered on purpose — the intermediate curves of a drag
 * are *stale*, and the only one worth writing is the newest. The last value always lands,
 * because the consumer keeps draining after the finger stops.
 *
 * Every mutator ends in [edit], which reads the edit target's settings, lets a lambda
 * compute the next ones and writes them back — the same single funnel the desktop's
 * `edit_eq_target` is, so no mutator has to know whether it is editing Default or an
 * output's own profile.
 */
class EqualizerViewModel(
    private val backend: Backend,
    private val feedback: ActionFeedback,
    private val activeOutput: ActiveOutputState,
    /** How long to hold a drag's writes together; one frame at 60 Hz. */
    private val frameMs: Long = FRAME_MS,
) : ViewModel() {

    private val _state = MutableStateFlow(EqualizerState())

    val state: StateFlow<EqualizerState> = _state.asStateFlow()

    private val writes = Channel<Pair<EqEditTarget, EqualizerSettings>>(Channel.CONFLATED)

    /**
     * The target the *user* picked, or null while the screen is still choosing for them.
     *
     * It has to be separate from `state.target`: `EqEditTarget.Default` is always a valid
     * target, so "is the current one still valid?" can never distinguish "the user asked
     * for Default" from "nobody has chosen yet" — and a screen opened on a car that
     * already has its own curve has to open on *that* curve
     * (`app_core::EqEditTarget::initial`), not on the default.
     */
    private var chosen: EqEditTarget? = null

    init {
        viewModelScope.launch {
            for ((target, settings) in writes) {
                backend.setTargetEqualizer(target, settings)
                    .reportFailure(feedback, UserAction.SetEqualizer)
                delay(frameMs)
            }
        }
        viewModelScope.launch {
            activeOutput.state.collect { output -> reload(output, _state.value.selected) }
        }
        // Synchronously, so the first frame is the real curve: the collector above would
        // also fill it in, but a frame later, and the graph would flash empty.
        refresh()
    }

    /**
     * Re-reads everything from the core. Called when the screen opens, after a profile is
     * created or removed, and when the route changes under it: all three are moments where
     * what is *playing* may no longer be what is on screen.
     */
    fun refresh() = reload(activeOutput.current, _state.value.selected)

    fun selectTarget(target: EqEditTarget) {
        chosen = target
        show(
            target = target,
            settings = backend.targetEqualizer(target),
            output = activeOutput.current,
            profiles = backend.outputProfiles(),
            selected = 0,
        )
    }

    fun selectPoint(index: Int) {
        _state.value = _state.value.copy(selected = index.coerceIn(0, maxOf(0, _state.value.points.size - 1)))
    }

    // ---- the graph ----

    /**
     * A handle dragged to (`hz`, `gainDb`). Both are clamped by the core, not here; the
     * gain of a low/high-pass is ignored by the engine, so it is left alone rather than
     * written with whatever y the finger was at.
     */
    fun dragPoint(index: Int, hz: Float, gainDb: Float) {
        updatePoint(index) { point ->
            point.copy(
                frequencyHz = hz,
                gainDb = if (point.kind.usesGain) gainDb else point.gainDb,
            )
        }
    }

    /** Double-tap a handle: back to flat, keeping its frequency, Q and kind. */
    fun resetPointGain(index: Int) = updatePoint(index) { it.copy(gainDb = 0f) }

    fun setPointFrequency(index: Int, hz: Float) = updatePoint(index) { it.copy(frequencyHz = hz) }

    fun setPointGain(index: Int, gainDb: Float) = updatePoint(index) { it.copy(gainDb = gainDb) }

    fun setPointQ(index: Int, q: Float) = updatePoint(index) { it.copy(q = q) }

    fun setPointKind(index: Int, kind: BandKind) = updatePoint(index) { it.copy(kind = kind) }

    fun setPointEnabled(index: Int, enabled: Boolean) = updatePoint(index) { it.copy(enabled = enabled) }

    /** Long-press empty space, or the "Add point" button. Refused at twelve points. */
    fun addPoint(hz: Float, gainDb: Float) {
        val current = _state.value
        if (!current.canAddPoint) return
        val point = EqPoint(BandKind.Peak, hz, gainDb, EqLimits.DEFAULT_Q, enabled = true)
        edit(selected = current.points.size) { settings, points ->
            settings.asCustom(points + point)
        }
    }

    /** Refused at one point: the graph always has something to drag (`MIN_POINTS`). */
    fun removePoint(index: Int) {
        val current = _state.value
        if (!current.canRemovePoint || index !in current.points.indices) return
        edit(selected = (index - 1).coerceAtLeast(0)) { settings, points ->
            settings.asCustom(points.filterIndexed { at, _ -> at != index })
        }
    }

    // ---- the top of the screen ----

    fun setPreset(preset: EqPreset) = edit(selected = 0) { settings, _ -> settings.copy(preset = preset) }

    fun setPreamp(preampDb: Float) = edit { settings, _ -> settings.copy(preampDb = preampDb) }

    /** The one-click answer, from the core — never a number this side invents. */
    fun autoPreamp() = edit { settings, _ -> settings.copy(preampDb = backend.eqAutoPreampDb(settings)) }

    fun setAutoHeadroom(enabled: Boolean) = edit { settings, _ -> settings.copy(autoHeadroom = enabled) }

    /**
     * "Reset": Flat with the drawn curve and the pre-amp thrown away, which is more than
     * picking the Flat pill does (that keeps both underneath for an A/B comparison). Resets
     * whichever profile is the edit target, not necessarily Default.
     */
    fun reset() = edit(selected = 0) { _, _ -> EqualizerState.FLAT }

    // ---- per-output profiles ----

    /** "Use a separate EQ for \<output\>": a copy of the default, and edit it right away. */
    fun createProfileForCurrentOutput() {
        val output = activeOutput.current ?: return
        viewModelScope.launch {
            val created = backend.createOutputProfile(output)
                .reportFailure(feedback, UserAction.CreateOutputProfile, subject = output.label)
            if (created) selectTarget(EqEditTarget.Output(output.key)) else refresh()
        }
    }

    /**
     * "Use the default EQ for \<output\>", and the Remove buttons of the outputs list.
     * Immediate and without a confirmation — decision D12, the same one-click removal the
     * desktop's list uses.
     */
    fun removeProfile(key: String, label: String) {
        viewModelScope.launch {
            backend.removeOutputProfile(key)
                .reportFailure(feedback, UserAction.RemoveOutputProfile, subject = label)
            if (_state.value.target == EqEditTarget.Output(key)) {
                selectTarget(EqEditTarget.Default)
            } else {
                refresh()
            }
        }
    }

    // ---- the plumbing ----

    /**
     * Re-resolves the edit target against `output` and puts its curve on screen. The one
     * path for "the screen opened", "a profile was created or removed" and "the route
     * changed under it": all three can invalidate the target, and a car whose own profile
     * has just appeared has to become what is on screen.
     */
    private fun reload(output: OutputInfo?, selected: Int) {
        val profiles = backend.outputProfiles()
        val keys = profiles.map { it.key }
        // A target the user picked survives, unless it names an output that is no longer
        // playing or no longer has a profile — then fall back the way opening would choose.
        val target = chosen?.takeIf { it.isStillValid(output, keys) } ?: initialTarget(output, keys)
        chosen = target
        show(target, backend.targetEqualizer(target), output, profiles, selected)
    }

    private fun updatePoint(index: Int, change: (EqPoint) -> EqPoint) {
        if (index !in _state.value.points.indices) return
        edit { settings, points ->
            settings.asCustom(points.mapIndexed { at, point -> if (at == index) change(point) else point })
        }
    }

    /**
     * The one funnel every edit goes through: next settings from the current ones and the
     * resolved points, shown at once and written coalesced.
     */
    private fun edit(
        selected: Int = _state.value.selected,
        next: (EqualizerSettings, List<EqPoint>) -> EqualizerSettings,
    ) {
        val current = _state.value
        val settings = next(current.settings, current.points)
        val target = current.target
        show(target, settings, current.currentOutput, current.profiles, selected)
        writes.trySend(target to settings)
    }

    /**
     * Puts a settings record on screen: the core resolves its points, its curve, its peak
     * boost and its auto-preamp answer, so the drawn curve is always the designed one.
     */
    private fun show(
        target: EqEditTarget,
        settings: EqualizerSettings,
        output: OutputInfo?,
        profiles: List<OutputProfile>,
        selected: Int,
    ) {
        val points = backend.eqPoints(settings)
        _state.value = EqualizerState(
            target = target,
            settings = settings,
            points = points,
            curveDb = backend.eqResponseCurve(settings, EqLimits.GRAPH_SAMPLE_RATE, CURVE_POINTS),
            selected = selected.coerceIn(0, maxOf(0, points.size - 1)),
            currentOutput = output,
            profiles = profiles.sortedBy { it.label.lowercase() },
            peakBoostDb = backend.eqPeakBoostDb(settings),
            autoPreampDb = backend.eqAutoPreampDb(settings),
            canAskForOutputName = EqOutputNaming.canAskFor(output),
        )
    }

    private fun EqualizerSettings.asCustom(points: List<EqPoint>) =
        copy(preset = EqPreset.Custom, customPoints = points)

    private fun EqEditTarget.isStillValid(output: OutputInfo?, keys: List<String>): Boolean = when (this) {
        EqEditTarget.Default -> true
        // An output target stays valid only while it is still the live route *and* still
        // has a profile: either one gone and the screen would be editing a profile that is
        // neither playing nor existing.
        is EqEditTarget.Output -> key == output?.key && key in keys
    }

    private fun initialTarget(output: OutputInfo?, keys: List<String>): EqEditTarget =
        // `app_core::EqEditTarget::initial`: "This output" exactly when it already has its
        // own profile, because that is the curve the listener is hearing.
        if (output != null && output.key in keys) EqEditTarget.Output(output.key) else EqEditTarget.Default

    companion object {
        /** One frame at 60 Hz. The brief's "at most one write per frame", as a number. */
        const val FRAME_MS = 16L

        /**
         * How many frequencies the drawn curve is sampled at. The desktop uses
         * `app_core::GRAPH_POINTS`; a phone graph is about a third the width, and 160
         * samples is still finer than one per pixel while being a third of the FFI copy on
         * every drag step.
         */
        const val CURVE_POINTS = 160
    }
}
