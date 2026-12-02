package com.vanwaaij.dunlin.ui.screens.equalizer

import com.vanwaaij.dunlin.audio.ActiveOutputState
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputKind
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * The equalizer screen's behaviour, over the real [FakeBackend] rather than a mock: the
 * fake implements the same eleven members the Rust core does with the same create/remove/
 * resolve semantics, so these tests exercise the resolution the screen depends on instead
 * of a restatement of it.
 *
 * What is covered: the edit target (initial choice, switching, what happens when the route
 * changes under the screen), creating and removing a profile, the write coalescing, and the
 * screen state for a flat, a boosted and a low-pass curve.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class EqualizerViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val car = OutputInfo("bluetooth:Car", "Car (Bluetooth)", OutputKind.Bluetooth)
    private val headphones = OutputInfo("wired", "Headphones (wired)", OutputKind.Wired)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(
        backend: FakeBackend = FakeBackend(),
        active: ActiveOutputState = ActiveOutputState(),
    ) = EqualizerViewModel(backend, ActionFeedback(), active, frameMs = 0)

    /**
     * What a route change *is*, in one call: the backend is told (so its own resolution
     * switches the playing curve) and the screen's holder is told (so the UI follows).
     * `playback.ActiveOutputs.refresh` does exactly these two together, and a test that
     * did only one of them would be testing a state the app never reaches.
     */
    private fun report(backend: FakeBackend, active: ActiveOutputState, output: OutputInfo?) {
        backend.setActiveOutput(output)
        active.report(output)
    }

    // ---- the edit target ----

    @Test
    fun `with no output known, the only target is Default`() = runTest(dispatcher) {
        val model = viewModel()
        advanceUntilIdle()
        assertEquals(EqEditTarget.Default, model.state.value.target)
        assertEquals(null, model.state.value.currentOutput)
        assertFalse(model.state.value.currentOutputHasProfile)
    }

    @Test
    fun `an output with no profile of its own opens on Default`() = runTest(dispatcher) {
        val active = ActiveOutputState().also { it.report(car) }
        val model = viewModel(active = active)
        advanceUntilIdle()
        assertEquals(EqEditTarget.Default, model.state.value.target)
        assertEquals(car, model.state.value.currentOutput)
    }

    @Test
    fun `an output that already has its own profile opens on This output`() = runTest(dispatcher) {
        val backend = FakeBackend()
        backend.createOutputProfile(car)
        val active = ActiveOutputState().also { it.report(car) }

        val model = viewModel(backend, active)
        advanceUntilIdle()

        // `EqEditTarget::initial`: the curve the listener is actually hearing.
        assertEquals(EqEditTarget.Output(car.key), model.state.value.target)
        assertTrue(model.state.value.currentOutputHasProfile)
        assertFalse(model.state.value.editingDefaultWhileOverridden)
    }

    @Test
    fun `editing Default while the live output overrides it says so`() = runTest(dispatcher) {
        val backend = FakeBackend()
        backend.createOutputProfile(car)
        val model = viewModel(backend, ActiveOutputState().also { it.report(car) })
        advanceUntilIdle()

        model.selectTarget(EqEditTarget.Default)
        advanceUntilIdle()

        assertTrue(model.state.value.editingDefaultWhileOverridden)
    }

    @Test
    fun `the route changing under the screen drops a target that is no longer on it`() = runTest(dispatcher) {
        val backend = FakeBackend()
        backend.createOutputProfile(car)
        val active = ActiveOutputState().also { it.report(car) }
        val model = viewModel(backend, active)
        advanceUntilIdle()
        assertEquals(EqEditTarget.Output(car.key), model.state.value.target)

        // Out of the car, into the headphones: "This output" named the car, which is no
        // longer what is playing, so the screen falls back the way opening it would.
        report(backend, active, headphones)
        advanceUntilIdle()

        assertEquals(EqEditTarget.Default, model.state.value.target)
        assertEquals(headphones, model.state.value.currentOutput)
    }

    // ---- per-output profiles, which is the owner's actual goal ----

    @Test
    fun `the car and the headphones keep separate curves`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val active = ActiveOutputState()
        report(backend, active, car)
        val model = viewModel(backend, active)
        advanceUntilIdle()

        // "Use a separate EQ for Car (Bluetooth)", then boost its bass.
        model.createProfileForCurrentOutput()
        advanceUntilIdle()
        assertEquals(EqEditTarget.Output(car.key), model.state.value.target)

        model.setPointKind(0, BandKind.LowShelf)
        model.setPointFrequency(0, 80f)
        model.setPointGain(0, 6f)
        advanceUntilIdle()

        val carCurve = backend.targetEqualizer(EqEditTarget.Output(car.key))
        assertEquals(6f, carCurve.customPoints[0].gainDb, 1e-4f)
        // The default is untouched: that is the whole request.
        assertTrue(backend.defaultEqualizer().customPoints.all { it.gainDb == 0f })

        // And the headphones, with no profile, play the default.
        report(backend, active, headphones)
        advanceUntilIdle()
        assertNotEquals(carCurve, backend.effectiveEqualizer())
        assertEquals(backend.defaultEqualizer(), backend.effectiveEqualizer())

        // Back in the car, the car's curve is what plays again, with no further action.
        report(backend, active, car)
        advanceUntilIdle()
        assertEquals(carCurve, backend.effectiveEqualizer())
    }

    @Test
    fun `removing a profile puts that output back on the default and moves the editor`() =
        runTest(dispatcher) {
            val backend = FakeBackend()
            val model = viewModel(backend, ActiveOutputState().also { it.report(car) })
            advanceUntilIdle()
            model.createProfileForCurrentOutput()
            advanceUntilIdle()

            model.removeProfile(car.key, car.label)
            advanceUntilIdle()

            assertEquals(EqEditTarget.Default, model.state.value.target)
            assertTrue(backend.outputProfiles().isEmpty())
            assertFalse(model.state.value.currentOutputHasProfile)
            assertEquals(backend.defaultEqualizer(), backend.effectiveEqualizer())
        }

    @Test
    fun `a profile starts as a copy of the default, not as a flat curve`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val model = viewModel(backend, ActiveOutputState().also { it.report(car) })
        advanceUntilIdle()
        model.setPreset(EqPreset.Rock)
        advanceUntilIdle()
        val default = backend.defaultEqualizer()

        model.createProfileForCurrentOutput()
        advanceUntilIdle()

        assertEquals(default, backend.targetEqualizer(EqEditTarget.Output(car.key)))
    }

    @Test
    fun `the outputs list is every profile, sorted, and survives the output going away`() =
        runTest(dispatcher) {
            val backend = FakeBackend()
            backend.createOutputProfile(headphones)
            backend.createOutputProfile(car)
            val model = viewModel(backend, ActiveOutputState())
            advanceUntilIdle()

            assertEquals(
                listOf("Car (Bluetooth)", "Headphones (wired)"),
                model.state.value.profiles.map { it.label },
            )

            // Nothing is connected, and the car's profile can still be removed — the only
            // way to get rid of a curve for a car you are not sitting in.
            model.removeProfile(car.key, car.label)
            advanceUntilIdle()
            assertEquals(listOf("Headphones (wired)"), model.state.value.profiles.map { it.label })
        }

    // ---- writes ----

    @Test
    fun `a drag's writes are coalesced and the last one always lands`() = runTest(dispatcher) {
        val backend = CountingBackend()
        val model = EqualizerViewModel(backend, ActionFeedback(), ActiveOutputState(), frameMs = 0)
        advanceUntilIdle()
        backend.writes = 0

        // Forty touch events in one frame, as a drag across the graph produces.
        repeat(40) { step -> model.dragPoint(0, 100f + step * 10f, step.toFloat() / 4f) }
        advanceUntilIdle()

        assertTrue("40 drag steps became ${backend.writes} writes", backend.writes < 40)
        assertEquals(
            "whatever is coalesced away, the newest curve has to reach the core",
            model.state.value.points[0].frequencyHz,
            backend.lastWritten?.customPoints?.get(0)?.frequencyHz ?: -1f,
            1e-4f,
        )
    }

    @Test
    fun `the state moves on every step even though the writes do not`() = runTest(dispatcher) {
        val backend = CountingBackend()
        val model = EqualizerViewModel(backend, ActionFeedback(), ActiveOutputState(), frameMs = 0)
        advanceUntilIdle()

        model.dragPoint(0, 440f, 4f)
        // No `advanceUntilIdle`: the screen must be right before the coroutine runs, or a
        // drag would lag a frame behind the finger.
        assertEquals(440f, model.state.value.points[0].frequencyHz, 1f)
        assertEquals(4f, model.state.value.points[0].gainDb, 1e-4f)
    }

    // ---- points ----

    @Test
    fun `editing a named preset's point materialises that preset as the custom curve`() =
        runTest(dispatcher) {
            val backend = FakeBackend()
            val model = viewModel(backend)
            advanceUntilIdle()
            model.setPreset(EqPreset.Rock)
            advanceUntilIdle()
            val rockPoints = model.state.value.points
            assertEquals("every named preset is the ten ISO centres", 10, rockPoints.size)

            model.setPointGain(0, 9f)
            advanceUntilIdle()

            // The desktop's `with_point_updated`: Custom, starting from the preset's shape.
            assertEquals(EqPreset.Custom, model.state.value.settings.preset)
            assertEquals(9f, model.state.value.points[0].gainDb, 1e-4f)
            assertEquals(rockPoints[1].gainDb, model.state.value.points[1].gainDb, 1e-4f)
        }

    @Test
    fun `points can be added up to twelve and removed down to one`() = runTest(dispatcher) {
        val model = viewModel()
        advanceUntilIdle()
        model.setPreset(EqPreset.Custom)
        advanceUntilIdle()
        assertEquals(1, model.state.value.points.size)

        repeat(EqLimits.MAX_POINTS + 3) { model.addPoint(1_000f, 1f) }
        advanceUntilIdle()
        assertEquals(EqLimits.MAX_POINTS, model.state.value.points.size)
        assertFalse(model.state.value.canAddPoint)

        repeat(EqLimits.MAX_POINTS + 3) { model.removePoint(0) }
        advanceUntilIdle()
        assertEquals(EqLimits.MIN_POINTS, model.state.value.points.size)
        assertFalse(model.state.value.canRemovePoint)
    }

    @Test
    fun `a double-tap flattens a point and keeps everything else about it`() = runTest(dispatcher) {
        val model = viewModel()
        advanceUntilIdle()
        model.setPreset(EqPreset.Custom)
        model.setPointKind(0, BandKind.HighShelf)
        model.setPointFrequency(0, 6_000f)
        model.setPointQ(0, 2.5f)
        model.setPointGain(0, -7f)
        advanceUntilIdle()

        model.resetPointGain(0)
        advanceUntilIdle()

        val point = model.state.value.points[0]
        assertEquals(0f, point.gainDb, 1e-4f)
        assertEquals(BandKind.HighShelf, point.kind)
        assertEquals(6_000f, point.frequencyHz, 1f)
        assertEquals(2.5f, point.q, 1e-3f)
    }

    @Test
    fun `a cutoff's gain is left alone by a vertical drag, because the engine ignores it`() =
        runTest(dispatcher) {
            val model = viewModel()
            advanceUntilIdle()
            model.setPreset(EqPreset.Custom)
            model.setPointGain(0, 5f)
            model.setPointKind(0, BandKind.LowPass)
            advanceUntilIdle()

            model.dragPoint(0, 8_000f, -12f)
            advanceUntilIdle()

            assertEquals("the frequency follows the finger", 8_000f, model.state.value.points[0].frequencyHz, 1f)
            assertEquals("the gain does not", 5f, model.state.value.points[0].gainDb, 1e-4f)
        }

    // ---- what the screen says about a curve ----

    @Test
    fun `a flat curve reads as flat, a boosted one does not`() = runTest(dispatcher) {
        val model = viewModel()
        advanceUntilIdle()
        assertTrue(model.state.value.isFlat)
        assertEquals(0.0, model.state.value.peakBoostDb, 1e-9)

        model.setPreset(EqPreset.Custom)
        model.setPointGain(0, 8f)
        advanceUntilIdle()

        assertFalse(model.state.value.isFlat)
        assertTrue("a boost has to show as one", model.state.value.peakBoostDb > 0.0)
        assertTrue("and the auto-preamp has to answer with a cut", model.state.value.autoPreampDb < 0f)
    }

    @Test
    fun `a pre-amp alone is not flat, because the engine is no longer bypassed`() = runTest(dispatcher) {
        val model = viewModel()
        advanceUntilIdle()
        model.setPreamp(-3f)
        advanceUntilIdle()
        assertFalse(model.state.value.isFlat)
    }

    @Test
    fun `a low-pass curve rolls off, and its handle rides the curve rather than its gain`() =
        runTest(dispatcher) {
            val model = viewModel()
            advanceUntilIdle()
            model.setPreset(EqPreset.Custom)
            model.setPointKind(0, BandKind.LowPass)
            model.setPointFrequency(0, 2_000f)
            advanceUntilIdle()

            val state = model.state.value
            assertFalse("a cutoff is never flat: it filters", state.isFlat)
            assertTrue("the top of the range has to be down", state.curveDb.last() < -6.0)
            // The handle is read off the drawn curve, not off gain_db, so it is below the
            // 0 dB line rather than on it.
            assertTrue(state.handleYFraction(state.points[0]) > EqAxis.dbToFraction(0f))
        }

    @Test
    fun `Reset throws the curve and the pre-amp away, and only for the target being edited`() =
        runTest(dispatcher) {
            val backend = FakeBackend()
            val model = viewModel(backend, ActiveOutputState().also { it.report(car) })
            advanceUntilIdle()
            model.setPreset(EqPreset.Rock)
            model.setPreamp(-4f)
            advanceUntilIdle()
            model.createProfileForCurrentOutput()
            advanceUntilIdle()

            model.reset()
            advanceUntilIdle()

            assertEquals(EqualizerState.FLAT, backend.targetEqualizer(EqEditTarget.Output(car.key)))
            // Default kept its Rock curve: Reset is per profile, like every other control.
            assertEquals(EqPreset.Rock, backend.defaultEqualizer().preset)
            assertEquals(-4f, backend.defaultEqualizer().preampDb, 1e-4f)
        }

    @Test
    fun `picking Flat keeps the drawn curve underneath, so it is an A-B switch`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val model = viewModel(backend)
        advanceUntilIdle()
        model.setPreset(EqPreset.Custom)
        model.setPointGain(0, 7f)
        advanceUntilIdle()

        model.setPreset(EqPreset.Flat)
        advanceUntilIdle()

        assertTrue(model.state.value.isFlat)
        assertEquals(
            "the curve is still in the record, which is what Reset is for and Flat is not",
            7f,
            backend.defaultEqualizer().customPoints[0].gainDb,
            1e-4f,
        )
    }

    /**
     * A [FakeBackend] that counts the writes, for the coalescing test. Interface
     * delegation rather than a subclass: [FakeBackend] stays final, and the one member
     * this test cares about is the only one written out.
     */
    private class CountingBackend(private val inner: FakeBackend = FakeBackend()) : Backend by inner {
        var writes = 0
        var lastWritten: EqualizerSettings? = null

        override suspend fun setTargetEqualizer(
            target: EqEditTarget,
            settings: EqualizerSettings,
        ): BackendResult<Unit> {
            writes++
            lastWritten = settings
            return inner.setTargetEqualizer(target, settings)
        }
    }
}
