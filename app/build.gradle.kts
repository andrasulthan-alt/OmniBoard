plugins {
    // AGP 9 has built-in Kotlin: do NOT add org.jetbrains.kotlin.android
    id("com.android.application") version "9.4.0"
}

android {
    namespace = "io.github.andrasulthan.omniboard"
    compileSdk = 37

    defaultConfig {
        applicationId = "io.github.andrasulthan.omniboard"
        minSdk = 26
        targetSdk = 36
        versionCode = 9
        versionName = "1.1.1"
    }

    signingConfigs {
        create("release") {
            val ks = System.getenv("KEYSTORE_FILE")
            if (ks != null) {
                storeFile = file(ks)
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS")
                keyPassword = System.getenv("KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = false
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (System.getenv("KEYSTORE_FILE") != null)
                signingConfigs.getByName("release")
            else
                signingConfigs.getByName("debug")
        }
    }

    // Release builds (gradle -PsplitApks): besides the APK for every phone,
    // one small APK per phone type that carries only that type's Rust library.
    // Debug builds (the device test) stay a single APK.
    splits {
        abi {
            isEnable = providers.gradleProperty("splitApks").isPresent
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64", "x86")
            isUniversalApk = true
        }
    }

    packaging {
        resources {
            // Kotlin's type descriptions are only read by kotlin-reflect, which
            // the app does not use.
            excludes += "kotlin/**"
        }
    }

    // No Google-signed dependency metadata blob in the APK
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
}
