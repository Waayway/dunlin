package com.vanwaaij.dunlin.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import com.vanwaaij.dunlin.di.AppContainer

/**
 * Bridges manual DI to `viewModel()`: the only thing a screen needs to get its ViewModel
 * built from the container, with no Hilt and no reflection.
 */
class ContainerViewModelFactory(
    private val container: AppContainer,
    private val build: (AppContainer) -> ViewModel,
) : ViewModelProvider.Factory {

    @Suppress("UNCHECKED_CAST")
    override fun <T : ViewModel> create(modelClass: Class<T>): T = build(container) as T
}
