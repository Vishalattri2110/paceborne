// SPDX-License-Identifier: Apache-2.0
// Kotlin comes with the Android plugin. `cargo xtask package android` fills in the library, the
// icons, the voices and the web view's own Kotlin files before it starts Gradle.
plugins {
    id("com.android.application")
}

android {
    namespace = "io.github.ericcurtin.paceborne"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.github.ericcurtin.paceborne"
        minSdk = providers.gradleProperty("minSdk").get().toInt()
        targetSdk = 36
        versionCode = providers.gradleProperty("versionCode").get().toInt()
        versionName = providers.gradleProperty("versionName").get()
    }
    buildFeatures {
        buildConfig = true
    }
    buildTypes {
        getByName("release") {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "keep.pro", "proguard-wry.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    androidResources {
        // Packs are compressed already and are copied out once.
        noCompress += "pack"
    }
    packaging {
        jniLibs.useLegacyPackaging = true
        resources.excludes += setOf("META-INF/*.version", "META-INF/**/LICENSE.txt", "kotlin/**", "DebugProbesKt.bin")
    }
    lint {
        checkReleaseBuilds = false
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
}
