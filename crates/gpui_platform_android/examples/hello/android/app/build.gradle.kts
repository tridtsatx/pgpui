plugins {
    id("com.android.application")
}

android {
    namespace = "dev.hdvt.gpui.hello"
    compileSdk = 36
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "dev.hdvt.gpui.hello"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1"
        // The Rust library is built by `cargo ndk` into src/main/jniLibs (see ../build.sh).
        ndk { abiFilters += "arm64-v8a" }
    }

    sourceSets.getByName("main") {
        // GpuiActivity, shared by every gpui_android app.
        kotlin.directories.add("../../../../kotlin")
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

dependencies {
    // The Java half of GameActivity; android-activity (Rust) supplies the native glue and expects
    // exactly this release line. No prefab: the C++ glue comes from the crate.
    implementation("androidx.games:games-activity:4.4.0")
    // GameActivity extends AppCompatActivity but does not expose it to the compile classpath.
    implementation("androidx.appcompat:appcompat:1.8.0")
}
