package io.github.kerxs.xxtplus

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The drop in the floating bar: pressed flat by speed, back past its shape once, then at rest. */
@RunWith(AndroidJUnit4::class)
class JellyTest {
    private val frame = 16_000_000L

    /** Moves for [frames] at [speed] dp a second; what it was at its flattest and its least flat. */
    private fun Jelly.go(from: Int, frames: Int, x: Float, speed: Float): Pair<Float, Float> {
        var most = flat
        var least = flat
        for (i in 1..frames) {
            step(x + speed * i * 0.016f, (from + i) * frame)
            most = maxOf(most, flat)
            least = minOf(least, flat)
        }
        return most to least
    }

    @Test
    fun aFastPullPressesItAndItSpringsBack() {
        val fast = Jelly()
        fast.step(0f, 0)
        assertTrue(fast.go(0, 15, 0f, 1500f).first > 0.7f)
        val (_, least) = fast.go(15, 60, 360f, 0f)
        assertTrue("swings past its shape: $least", least < -0.02f && least > -0.5f)
        assertFalse("comes to rest", fast.moves)
        fast.rest()
        assertEquals(0f, fast.flat)
    }

    @Test
    fun aSlowPullAndALateFrameLeaveItAlone() {
        val slow = Jelly()
        slow.step(0f, 0)
        assertTrue(slow.go(0, 60, 0f, 60f).first < 0.1f)
        // the first step after a long time: no speed out of nothing
        val late = Jelly()
        late.step(500f, 0)
        assertEquals(0f, late.flat)
    }
}
