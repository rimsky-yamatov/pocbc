plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.pocbc.runtime"
    compileSdk = 34

    defaultConfig {
        applicationId = "{{APPLICATION_ID}}"
        minSdk = 24
        targetSdk = 34
        versionCode = {{VERSION_CODE}}
        versionName = "{{VERSION_NAME}}"
    }

    // Release signing: export POCBC_KEYSTORE / POCBC_KEYSTORE_PASSWORD / POCBC_KEY_ALIAS / POCBC_KEY_PASSWORD
    val keystore = System.getenv("POCBC_KEYSTORE")
    if (keystore != null) {
        signingConfigs {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("POCBC_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("POCBC_KEY_ALIAS")
                keyPassword = System.getenv("POCBC_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (keystore != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    packaging {
        jniLibs.useLegacyPackaging = false
    }
}
