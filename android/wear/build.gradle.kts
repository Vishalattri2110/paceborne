// SPDX-License-Identifier: Apache-2.0
// The small app for watches with Wear OS. It uses only what Android itself has.
plugins {
    id("com.android.application")
}

android {
    namespace = "io.github.ericcurtin.paceborne.watch"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.github.ericcurtin.paceborne.watch"
        // Wear OS 3.
        minSdk = 30
        targetSdk = 36
        versionCode = providers.gradleProperty("versionCode").get().toInt()
        versionName = providers.gradleProperty("versionName").get()
    }
    buildTypes {
        getByName("release") {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging {
        resources.excludes += setOf("META-INF/*.version", "kotlin/**", "DebugProbesKt.bin")
    }
    lint {
        checkReleaseBuilds = false
    }
}
