package io.github.kerxs.xxtplus

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Test builds ("1.1.0-Beta1"): older than the release of the same number (desktop updater::is_newer). */
@RunWith(AndroidJUnit4::class)
class VersionTest {
    @Test
    fun testBuildsUpdateToTheRelease() {
        assertTrue(Updater.newer("v1.1.0", "1.1.0-Beta1"))
        assertTrue(Updater.newer("1.1.0-Beta2", "1.1.0-Beta1"))
        assertFalse(Updater.newer("1.1.0-Beta1", "1.1.0"))
        assertFalse(Updater.newer("1.0.2", "1.1.0-Beta1"))
        assertTrue(Updater.newer("1.1.0-Beta1", "1.0.2"))
        assertTrue(Updater.newer("1.10.0", "1.9.2"))
        assertFalse(Updater.newer("1.0.1", "1.0.1"))
    }
}
