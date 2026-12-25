plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "io.github.kinneko.chibindroid.sample"
    compileSdk = 35

    defaultConfig {
        applicationId = "io.github.kinneko.chibindroid.sample"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.2.0"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    // The models are already compressed as far as they go; storing them keeps the first copy quick.
    androidResources {
        noCompress += listOf("gguf", "tsv", "lyx", "lbq")
    }
}

dependencies {
    implementation(project(":chibindroid"))
}
