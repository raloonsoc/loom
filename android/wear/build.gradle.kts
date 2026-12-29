plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

android {
    namespace = "bloom.wear"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        // The same name and signature as the phone's app: without them neither the two apps can talk nor the
        // watch opens this one when the phone plays.
        applicationId = "io.github.alejandro12120.bloom"
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        debug { applicationIdSuffix = ".debug" }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    androidResources { localeFilters += "en" }
    packaging { resources.excludes += setOf("META-INF/**", "kotlin/**", "**/*.kotlin_builtins", "DebugProbesKt.bin") }
    dependenciesInfo { includeInApk = false }
}

dependencies {
    implementation(project(":player"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.activity.compose)
    implementation(libs.wear.compose)
    implementation(libs.wear)
    implementation(libs.wear.tiles)
    implementation(libs.protolayout)
    implementation(libs.protolayout.expression)
    implementation(libs.coil.compose)
}
