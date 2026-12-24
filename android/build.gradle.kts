buildscript {
    repositories { mavenCentral() }
    // the Android plugin compiles Kotlin itself (since 9.0); this is the compiler it uses, the same
    // version as the Compose plugin below
    dependencies { classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0") }
}

plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
}
