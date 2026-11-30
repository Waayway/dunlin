plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

// ---------------------------------------------------------------------------------------
// The Rust side (phase 9e). apps/android has its own flake (JDK, Gradle, Android SDK); the
// Rust toolchain, the NDK and cargo-ndk live in the repository root flake. So every Rust
// step runs as `nix develop <repoRoot> --command <script>`: one shell per step, no
// assumption about what is on PATH when Gradle was started, and the same scripts the
// desktop gate uses.
//
// repoRoot: app/ -> apps/android (the Gradle root) -> apps -> the repository.
val repoRoot: File = rootDir.parentFile.parentFile
val rustLibsDir: File = File(repoRoot, "target/android-libs")
val uniffiKotlinDir: File = File(repoRoot, "target/bindings/kotlin")
val uniffiGeneratedDir = layout.buildDirectory.dir("generated/uniffi")

/**
 * The three release `libdunlin_ffi.so` files, in the `jniLibs.srcDirs` layout. Never
 * up-to-date on Gradle's side on purpose: cargo is the incremental layer and knows far
 * better than a timestamp on a directory whether a Rust change needs a relink. A warm run
 * is a few seconds; it is what makes "the APK was built from this commit" true.
 */
val buildRustLibs = tasks.register<Exec>("buildRustLibs") {
    group = "rust"
    description = "Builds libdunlin_ffi.so (release, stripped) for the three Android ABIs."
    workingDir = repoRoot
    commandLine(
        "nix",
        "develop",
        repoRoot.absolutePath,
        "--command",
        "scripts/build-android-libs.sh",
    )
    outputs.upToDateWhen { false }
}

/** `scripts/gen-bindings.sh` into target/bindings; see [generateUniffiBindings]. */
val runUniffiBindgen = tasks.register<Exec>("runUniffiBindgen") {
    group = "rust"
    description = "Runs the UniFFI generator over the built host cdylib."
    workingDir = repoRoot
    commandLine("nix", "develop", repoRoot.absolutePath, "--command", "scripts/gen-bindings.sh")
    // One cargo process at a time: the generator builds the host cdylib itself, and the
    // two scripts would otherwise contend for the same target/ lock.
    mustRunAfter(buildRustLibs)
    outputs.upToDateWhen { false }
}

/**
 * The generated Kotlin, copied into `app/build/generated/uniffi` and compiled as ordinary
 * source. NOT committed: it is regenerated from the library's own metadata on every build,
 * so there is no second copy of the FFI surface to keep in step.
 */
/**
 * Which ABIs the builds the owner installs carry.
 *
 * `arm64-v8a` only, for size: `libdunlin_ffi.so` is ~4 MiB per ABI and `libjnidispatch.so`
 * another ~100 KiB, so three ABIs would nearly treble an APK that is otherwise ~2 MiB
 * (staging) — and every phone the owner has is arm64. `armeabi-v7a` is only reachable on
 * 32-bit hardware older than this app's `minSdk 26` fleet, and `x86_64` is only an
 * emulator, which this project does not use (no KVM on the build host). Add it for one
 * build when an emulator *is* available:
 *
 *   ./gradlew :app:assembleDebug -Pdunlin.abi.x86_64
 *
 * The `release` build type is unfiltered and carries all three.
 */
val devAbis: Set<String> = buildSet {
    add("arm64-v8a")
    if (providers.gradleProperty("dunlin.abi.x86_64").isPresent) add("x86_64")
}

val generateUniffiBindings = tasks.register<Sync>("generateUniffiBindings") {
    group = "rust"
    description = "Copies the generated UniFFI Kotlin into app/build/generated/uniffi."
    dependsOn(runUniffiBindgen)
    from(uniffiKotlinDir)
    into(uniffiGeneratedDir)
}

android {
    namespace = "com.vanwaaij.dunlin"
    compileSdk = 36
    // Pinned to what apps/android/flake.nix installs: AGP would otherwise ask the SDK
    // manager to download its own default version into the read-only nix store.
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "com.vanwaaij.dunlin"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0-phase9a"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"

        // Which Backend the DI container builds. `fake` is the only one that works in
        // phase 9a; phase 8 will build with -Pdunlin.backend=rust once dunlin-ffi exists.
        // A build switch rather than a product flavour, so the debug APK keeps its plain
        // path (app/build/outputs/apk/debug/app-debug.apk) for sideloading.
        buildConfigField(
            "String",
            "BACKEND",
            "\"${providers.gradleProperty("dunlin.backend").getOrElse("fake")}\"",
        )
    }

    buildTypes {
        release {
            // R8 on: without it the APK carries every unused Compose class and starts
            // slower. The keep rules are in proguard-rules.pro.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            // A release APK is the one that may have to run on anything, so it carries
            // all three ABIs. Debug and staging do not (see `devAbis` below).
            ndk { abiFilters += setOf("arm64-v8a", "armeabi-v7a", "x86_64") }
        }
        debug {
            ndk { abiFilters += devAbis }
        }

        // The build the owner judges speed on. A debug APK is debuggable, not minified and
        // carries no baseline profile, which makes Compose several times slower than it is
        // in a real build; judging "the transitions are slow" on a debug build measures the
        // debug build. Staging is release (R8, resource shrinking, not debuggable) signed
        // with the debug key, so `adb install` works with no keystore to manage.
        //
        // applicationIdSuffix: it is what lets both builds sit on the phone at the same
        // time (com.vanwaaij.dunlin and com.vanwaaij.dunlin.staging are different packages
        // to the package manager), so the owner can compare them back to back without
        // uninstalling. The launcher activity keeps its name, so the adb commands only
        // differ in the package id.
        create("staging") {
            initWith(getByName("release"))
            applicationIdSuffix = ".staging"
            versionNameSuffix = "-staging"
            isDebuggable = false
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += listOf("release")
            ndk {
                abiFilters.clear()
                abiFilters += devAbis
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlin {
        compilerOptions {
            jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    sourceSets {
        getByName("main") {
            java.srcDirs("src/main/kotlin", uniffiGeneratedDir)
            // The three `target/android-libs/<abi>/libdunlin_ffi.so` that buildRustLibs
            // produces. Pointing straight at the cargo output means there is no copy of a
            // 4 MiB binary inside apps/android and nothing to forget to refresh.
            jniLibs.srcDirs(rustLibsDir)
        }
        getByName("test") { java.srcDirs("src/test/kotlin") }
        getByName("androidTest") { java.srcDirs("src/androidTest/kotlin") }
        getByName("debug") { java.srcDirs("src/debug/kotlin") }
    }

    lint {
        warningsAsErrors = false
        abortOnError = true
        disable += setOf("MissingTranslation", "UnusedResources")
    }

    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

// Stability and skippability reports from the Compose compiler. Off by default because the
// reports add a compiler pass to every module; turn them on for a measuring build:
//   ./gradlew :app:assembleDebug -Pdunlin.composeReports
// then read app/build/compose-reports/*-classes.txt (unstable classes) and *-composables.txt
// (restartable / skippable per composable).
if (providers.gradleProperty("dunlin.composeReports").isPresent) {
    composeCompiler {
        reportsDestination.set(layout.buildDirectory.dir("compose-reports"))
        metricsDestination.set(layout.buildDirectory.dir("compose-metrics"))
    }
}

// Every Kotlin compilation (main, unit tests, instrumented tests) needs the generated
// bindings on disk first. Declared explicitly rather than relying on AGP inferring a
// producer for a `srcDir`, which it does not do for a plain directory.
tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinCompile>().configureEach {
    dependsOn(generateUniffiBindings)
}

// The .so files have to exist before AGP merges jniLibs. `preBuild` is the anchor every
// variant hangs off; the name match is the belt to that braces, because the merge task is
// what would silently package an APK with no native library in it.
tasks.named("preBuild") { dependsOn(buildRustLibs) }
tasks.matching { it.name.contains("JniLibFolders") || it.name.contains("NativeLibs") }
    .configureEach { dependsOn(buildRustLibs) }

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.browser)
    implementation(libs.androidx.media3.session)
    implementation(libs.androidx.metrics.performance)

    implementation(platform(libs.compose.bom))
    implementation(libs.compose.runtime)
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.graphics)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material3.windowsize)
    implementation(libs.compose.material.icons.extended)
    debugImplementation(libs.compose.ui.tooling)

    // The UniFFI runtime. The @aar artifact is the Android one: it carries
    // libjnidispatch.so for every ABI, which is what the generated bindings load before
    // they can reach libdunlin_ffi.so. The plain jar carries desktop natives only.
    // `@aar` cannot be expressed in a version catalog entry (it is artifact-only
    // notation, not a module coordinate), so only the version comes from the catalog.
    implementation("net.java.dev.jna:jna:${libs.versions.jna.get()}@aar")
    // ... and the plain jar for the JVM unit tests, which run on the host and get no AAR
    // native payload. The mapping tests never load the library; the jar is there so the
    // generated types compile and so a future host-side smoke test could.
    testImplementation(libs.jna)

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)

    androidTestImplementation(libs.androidx.junit)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    debugImplementation(libs.compose.ui.test.manifest)
}
