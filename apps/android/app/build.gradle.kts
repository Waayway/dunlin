plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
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
            isMinifyEnabled = false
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
        getByName("main") { java.srcDirs("src/main/kotlin") }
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

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.navigation.compose)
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

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)

    androidTestImplementation(libs.androidx.junit)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    debugImplementation(libs.compose.ui.test.manifest)
}
