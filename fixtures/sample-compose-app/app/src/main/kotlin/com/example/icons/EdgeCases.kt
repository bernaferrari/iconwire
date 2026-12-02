package com.example.icons

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable

@Composable
fun EdgeCases() {
    Icon(
        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
        contentDescription = "Back",
    )

    Icon(
        imageVector = Icons.Outlined.Search,
        contentDescription = "Search",
    )

    Icon(
        imageVector = Icons.Filled.Menu,
        contentDescription = "Menu",
    )

    IconButton(onClick = {}) {
        Icon(
            imageVector = Icons.Outlined.Menu,
            contentDescription = null,
        )
    }
}
