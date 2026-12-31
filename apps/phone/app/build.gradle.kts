plugins {
    id("com.android.application")
    kotlin("plugin.compose")
}

// CI passes the version (-PappVersion=0.1.12); versionCode grows with it, which Android needs to accept an update
val appVersion = (findProperty("appVersion") as String?) ?: "0.1.0"
val parts = appVersion.split(".").map { it.toIntOrNull() ?: 0 }
val code = parts.getOrElse(0) { 0 } * 10000 + parts.getOrElse(1) { 0 } * 100 + parts.getOrElse(2) { 0 }

android {
    namespace = "app.turbomusic"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        // It lives beside today's app (app.turbomusic.android) until it can do everything that one does; then it takes over that id.
        applicationId = "app.turbomusic.next"
        minSdk = 29
        targetSdk = 36
        versionCode = code
        versionName = appVersion
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildFeatures { buildConfig = true }
    // the feedback toolbar: the engine's files, shared with nothing else here
    sourceSets { getByName("main") { kotlin.srcDir("../../android/feedback/src/main/kotlin") } }

    // The key of today's app, so that this one can become its update later. Android only takes an update signed with the same key: never replace it.
    signingConfigs {
        create("turbomusic") {
            storeFile = file("../../android/turbomusic.keystore")
            storePassword = "curator-personal"
            keyAlias = "curator"
            keyPassword = "curator-personal"
        }
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName("turbomusic")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "keep.pro")
        }
        debug { applicationIdSuffix = ".debug" }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

dependencies {
    // the design (styles, colours, glass, controls); it brings Compose with it
    implementation(project(":kit"))
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-session:1.5.1")
}
