plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.example.icons"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.example.icons"
        minSdk = 26
        targetSdk = 35
    }
}

dependencies {
    implementation(libs.compose.ui)
    implementation(libs.compose.material.icons.core)
    implementation(
        "androidx.compose.material:material-icons-extended"
    )
    implementation(libs.compose.material3)
}