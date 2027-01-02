import java.util.Properties

buildscript {
    repositories { mavenCentral() }
    // xz for the captcha model asset (syncSharedAssets); public domain / 0BSD, build time only
    dependencies { classpath("org.tukaani:xz:1.13") }
}

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The task core is the Rust library shared with the desktop app (rust/crates/xxt-android), built
// with cargo-ndk into build/generated/jniLibs. Needs: rustup targets aarch64-linux-android and
// x86_64-linux-android, `cargo install cargo-ndk`, and the NDK (ANDROID_NDK_HOME or sdk.dir/ndk).
val repoRoot: File = rootProject.projectDir.parentFile
val rustDir: File = repoRoot.resolve("rust")
// -Pxxtplus.promo=true (promo/phone_record.py only): the core plays the made-up run of
// rust/crates/xxt-core/src/promo.rs. Its own output folder, debug builds only (checked below).
val promo = providers.gradleProperty("xxtplus.promo").orNull == "true"
val rustLibs = layout.buildDirectory.dir(if (promo) "generated/jniLibs-promo" else "generated/jniLibs")
val sharedAssets = layout.buildDirectory.dir("generated/sharedAssets")
// -Pxxtplus.ocrModel=<path> (CI): the same file taken from the ddddocr package without installing it
val ocrModel: File = providers.gradleProperty("xxtplus.ocrModel").orNull?.let { file(it) }
    ?: repoRoot.resolve(".venv/Lib/site-packages/ddddocr/common_old.onnx")
var releaseStoreMissing = true
val testRelease = providers.gradleProperty("xxtplus.testRelease").orNull == "true"
// 调试工具 (xxt_core::debugtools) live behind cfg!(debug_assertions), and the core is always built
// with --release (size, speed): a build of debug tasks only (installDebug, connectedDebugAndroidTest …)
// turns the assertions on. Any Release task in the build keeps them off (checked again below).
val wanted = gradle.startParameter.taskNames.map { it.lowercase() }
val debugTools = wanted.isNotEmpty() && wanted.any { "debug" in it } && wanted.none { "release" in it }

val cargoBuild by tasks.registering(Exec::class) {
    description = "Builds libxxtplus.so (the Rust task core) for arm64-v8a and x86_64"
    workingDir = rustDir
    val local = rootProject.file("local.properties")
    val props = Properties()
    if (local.isFile) local.inputStream().use { stream -> props.load(stream) }
    val sdk: String? = props.getProperty("sdk.dir")
    val ndk = System.getenv("ANDROID_NDK_HOME")
        ?: sdk?.let { dir -> File(dir, "ndk").listFiles()?.filter { d -> d.isDirectory }?.maxByOrNull { d -> d.name }?.path }
    if (ndk != null) environment("ANDROID_NDK_HOME", ndk)
    // The NDK linker cannot open paths with non-ASCII characters (the project folder has a Chinese name, and
    // cargo resolves the junction to it): build in an ASCII folder of its own.
    environment("CARGO_TARGET_DIR", System.getenv("XXTPLUS_CARGO_ANDROID_DIR")
        ?: File(System.getProperty("user.home"), ".cache/xxtplus-cargo-android").path)
    // Panic locations name source files: shorten this machine's paths (user name, project folder)
    // to "cargo/…" and "xxtplus/…", as build_windows.ps1 does.
    val cargoHome = System.getenv("CARGO_HOME") ?: File(System.getProperty("user.home"), ".cargo").path
    environment("CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS", debugTools.toString())
    environment("CARGO_ENCODED_RUSTFLAGS", listOf(
        "--remap-path-prefix=$cargoHome=cargo",
        "--remap-path-prefix=${rustDir.canonicalPath}=xxtplus",
        "--remap-path-prefix=${rustDir.absolutePath}=xxtplus",
        // identical functions once (the Windows linker does this by itself) and compact relocations
        // (Android 6.0+): 0.8 MB less of each installed library
        "-Clink-arg=-Wl,--icf=all",
        "-Clink-arg=-Wl,--pack-dyn-relocs=android",
    ).joinToString("\u001f"))
    commandLine("cargo", "ndk", "-t", "arm64-v8a", "-t", "x86_64", "-P", "24",
        "-o", rustLibs.get().asFile.path, "build", "--release", "-p", "xxt-android",
        *(if (promo) arrayOf("--features", "xxt-android/promo") else emptyArray()))
    inputs.property("promo", promo)
    inputs.property("debugTools", debugTools)
    inputs.files(fileTree(rustDir.resolve("crates")) { exclude("**/target/**") }, rustDir.resolve("Cargo.toml"), rustDir.resolve("Cargo.lock"))
    outputs.dir(rustLibs)
    // cargo-ndk leaves a library alone that is newer than the one it would copy: after a debug build
    // the release APK got the core with 调试工具 in it
    doFirst { rustLibs.get().asFile.deleteRecursively() }
    doLast {
        // a text of the standard library's own checks, compiled in only with debug assertions
        val marker = "unsafe precondition(s) violated"
        val libs = rustLibs.get().asFile.walk().filter { it.name == "libxxtplus.so" }.toList()
        if (libs.size != 2) throw GradleException("应该有两个架构的 libxxtplus.so，实际 ${libs.size} 个")
        for (lib in libs) {
            val found = lib.readBytes().toString(Charsets.ISO_8859_1).contains(marker)
            if (found != debugTools) throw GradleException("${lib.parentFile.name} 的核心${if (found) "带着调试工具" else "没有调试工具"}，与这次构建不符")
        }
    }
}

// Files the core opens by path, copied out of the APK at start (TaskBridge.kt): the config
// template and the captcha model (the desktop's ddddocr model, taken from the build venv so both
// apps run the same file; 13 MB, not kept in the repository). The model goes in xz-compressed,
// ocr/common_old.onnx.xz (6.1 MB; the APK's Deflate made 6.5 of it); the core unpacks it in memory.
val syncSharedAssets by tasks.registering {
    val template = repoRoot.resolve("config_template.ini")
    inputs.files(template, ocrModel)
    outputs.dir(sharedAssets)
    doLast {
        if (!ocrModel.isFile) {
            throw GradleException("找不到验证码识别模型 $ocrModel：先在仓库根目录建好 .venv 并安装 requirements-dev.txt（含 ddddocr），或用 -Pxxtplus.ocrModel=<路径> 指定")
        }
        val out = sharedAssets.get().asFile
        out.deleteRecursively()
        File(out, "ocr").mkdirs()
        template.copyTo(File(out, "config_template.ini"), overwrite = true)
        val options = org.tukaani.xz.LZMA2Options(org.tukaani.xz.LZMA2Options.PRESET_MAX)
        org.tukaani.xz.XZOutputStream(File(out, "ocr/common_old.onnx.xz").outputStream().buffered(), options, org.tukaani.xz.XZ.CHECK_CRC64)
            .use { xz -> ocrModel.inputStream().use { it.copyTo(xz) } }
    }
}

android {
    namespace = "io.github.kerxs.xxtplus"
    // what the current AndroidX libraries need to compile; how the app behaves is targetSdk's matter
    compileSdk { version = release(37) { minorApiLevel = 1 } }

    defaultConfig {
        applicationId = "io.github.kerxs.xxtplus"
        minSdk = 24
        targetSdk = 35
        // versionCode = 100000 + major*10000 + minor*100 + patch; the 100000 keeps it above the codes
        // of old installs (below 100000), or the update would not install over them
        // a test build "1.1.0-Beta<n>" (shown "1.1.0 Beta<n>"): the release's code - 10 + n, so the
        // release of the same number installs over it (Beta10 has its code, which a phone also accepts; no Beta11)
        versionCode = 110201
        versionName = "1.2.1"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // Release key: never in the repository. Set xxtplus.storeFile / storePassword / keyAlias /
    // keyPassword in %USERPROFILE%\.gradle\gradle.properties. Every update must be signed with the
    // same key, or phones refuse to install it over the previous version.
    val releaseStore = providers.gradleProperty("xxtplus.storeFile").orNull
    releaseStoreMissing = releaseStore == null
    signingConfigs {
        if (releaseStore != null) {
            create("release") {
                storeFile = file(releaseStore)
                storePassword = providers.gradleProperty("xxtplus.storePassword").get()
                keyAlias = providers.gradleProperty("xxtplus.keyAlias").get()
                keyPassword = providers.gradleProperty("xxtplus.keyPassword").get()
            }
        }
    }

    // -Pxxtplus.testRelease=true: instrumented tests run against the R8-shrunk release build, to check
    // nothing the native library calls back into (TaskService.Sink) was shrunk away
    if (testRelease) testBuildType = "release"

    buildTypes {
        release {
            // R8: the two dex files were 39 MB of unshrunk library code (proguard-rules.pro).
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            testProguardFiles("test-proguard-rules.pro")
            if (testRelease) proguardFiles("test-release-keep.pro")
            // Published APKs are always signed with the release key: without it the build stops (see below).
            signingConfig = signingConfigs.findByName("release")
        }
    }

    sourceSets["main"].assets.srcDir(sharedAssets.get().asFile)
    sourceSets["main"].jniLibs.srcDir(rustLibs.get().asFile)
    // the made-up exam page of the 屏幕读题 tests (ScreenReadTest), shared with the desktop's
    sourceSets["androidTest"].assets.srcDir("../../rust/crates/xxt-core/tests/fixtures/screen")

    // The native library is compressed inside the APK (a much smaller download); the system unpacks it
    // when installing.
    packaging { jniLibs { useLegacyPackaging = true } }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
}

// A release build without the release key would be an APK that cannot update the installed app.
gradle.taskGraph.whenReady {
    if (releaseStoreMissing && allTasks.any { it.name.contains("Release") && it.project == project }) {
        throw GradleException("发布包必须用正式签名：在 %USERPROFILE%\\.gradle\\gradle.properties 里设置 xxtplus.storeFile / storePassword / keyAlias / keyPassword")
    }
}

// The native run calls TaskService.Sink.emit(String) by name (proguard-rules.pro). If R8 renamed or
// removed it, a release build would run tasks without showing a single event: stop the build instead.
tasks.matching { it.name == "minifyReleaseWithR8" }.configureEach {
    doLast {
        val mapping = layout.buildDirectory.file("outputs/mapping/release/mapping.txt").get().asFile
        if (mapping.isFile) {
            val lines = mapping.readLines()
            val start = lines.indexOfFirst { it.startsWith("io.github.kerxs.xxtplus.TaskService\$Sink -> io.github.kerxs.xxtplus.TaskService\$Sink:") }
            val kept = start >= 0 && lines.drop(start + 1).takeWhile { it.startsWith(" ") || it.startsWith("#") }
                .any { it.contains("void emit(java.lang.String)") && it.trimEnd().endsWith("-> emit") }
            if (!kept) throw GradleException("R8 改掉了 TaskService\$Sink.emit：原生库按名字回调它，检查 proguard-rules.pro")
        }
    }
}

if (debugTools) {
    gradle.taskGraph.whenReady {
        if (allTasks.any { it.name.contains("Release") }) {
            throw GradleException("调试工具只能用于调试包：这次构建里有发布任务，请分开构建")
        }
    }
}

if (promo) {
    gradle.taskGraph.whenReady {
        if (allTasks.any { it.name.contains("Release") }) {
            throw GradleException("-Pxxtplus.promo=true 只能用于调试包（宣传视频录制），不能构建发布包")
        }
    }
}

tasks.named("preBuild") { dependsOn(cargoBuild, syncSharedAssets) }
tasks.matching { it.name.startsWith("merge") && it.name.endsWith("JniLibFolders") }.configureEach { dependsOn(cargoBuild) }

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2026.12.00")
    implementation(composeBom)
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    // 液态玻璃 (Glass.kt): what lies under a pane, blurred, bent at the rim and spread into its colours
    implementation("io.github.kyant0:backdrop:2.0.1")
    implementation("androidx.compose.ui:ui-tooling-preview")
    debugImplementation("androidx.compose.ui:ui-tooling")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    // PromoScript.kt (promo videos; skipped unless run with -e promo true)
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.4.1")
}
