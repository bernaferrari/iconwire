package com.example.icons

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable

@Composable
fun MainScreen() {
    Icon(Icons.Filled.Favorite, contentDescription = "Favorite")
    Icon(Icons.Outlined.Settings, contentDescription = "Settings")
    Icon(Favorite, contentDescription = "Aliased favorite")
    val backup = androidx.compose.material.icons.filled.Home
    Icon(backup, contentDescription = "FQN home")
}