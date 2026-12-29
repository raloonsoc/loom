plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

android {
    namespace = "bloom"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        applicationId = "io.github.alejandro12120.bloom"
        minSdk = 31
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        resValue("string", "package_name", applicationId!!)
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            resValue("string", "package_name", "io.github.alejandro12120.bloom.debug")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Signed with the local debug key until there is a real release key.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        resValues = true
    }
    androidResources { localeFilters += "en" }
    packaging { resources.excludes += setOf("META-INF/**", "kotlin/**", "**/*.kotlin_builtins", "DebugProbesKt.bin") }
    // Google's library for the watch brings an old Fragment that nothing here uses.
    lint { disable += "InvalidFragmentVersionForActivityResult" }
    dependenciesInfo { includeInApk = false }
}

dependencies {
    implementation(project(":player"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.activity.compose)
    implementation(libs.coil.compose)
    implementation(libs.coil.okhttp)
}
