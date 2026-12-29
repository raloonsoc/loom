plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.serialization)
}

android {
    namespace = "bloom.player"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig { minSdk = 30 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    api(project(":core"))
    api(libs.androidx.core)
    api(libs.coroutines.android)
    api(libs.coroutines.guava)
    api(libs.media3.exoplayer)
    api(libs.media3.session)
    api(libs.media3.okhttp)
    api(libs.wearable)
    api(libs.coroutines.play)
    testImplementation(libs.kotlin.test)
}
