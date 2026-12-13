package {{PKG}}.ui.components

import android.app.DatePickerDialog
import android.content.Context
import java.util.Calendar
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import {{PKG}}.navigation.AppNavigator
import {{PKG}}.navigation.LocalOpenDrawer
import {{PKG}}.navigation.LocalTopTabs
import {{PKG}}.ui.theme.AppTokens

/**
 * Standard screen frame: top bar (with back button when [showBack]), optional actions and floating
 * action button, and the screen content. Use it for every screen so the app looks consistent.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppScreen(
    title: String,
    nav: AppNavigator,
    showBack: Boolean = false,
    actions: @Composable RowScope.() -> Unit = {},
    floatingActionButton: @Composable () -> Unit = {},
    content: @Composable (PaddingValues) -> Unit,
) {
    val barColors = TopAppBarDefaults.topAppBarColors(
        containerColor = if (AppTokens.GradientBackground) Color.Transparent else MaterialTheme.colorScheme.background,
    )
    val openDrawer = LocalOpenDrawer.current
    val topTabs = LocalTopTabs.current
    val navigationIcon: @Composable () -> Unit = {
        if (showBack) {
            IconButton(onClick = { nav.back() }) { Icon(Icons.Filled.ArrowBack, contentDescription = "Back") }
        } else if (openDrawer != null) {
            IconButton(onClick = openDrawer) { Icon(Icons.Filled.Menu, contentDescription = "Menu") }
        }
    }
    Scaffold(
        containerColor = Color.Transparent,
        contentWindowInsets = androidx.compose.foundation.layout.WindowInsets(0, 0, 0, 0),
        topBar = {
          Column {
            if (AppTokens.LargeTitles && !showBack) {
                LargeTopAppBar(title = { Text(title) }, navigationIcon = navigationIcon, actions = actions, colors = barColors)
            } else {
                TopAppBar(
                    title = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    navigationIcon = navigationIcon,
                    actions = actions,
                    colors = barColors,
                )
            }
            if (!showBack && topTabs != null) {
                TabRow(selectedTabIndex = topTabs.selected, containerColor = MaterialTheme.colorScheme.surface.copy(alpha = AppTokens.SurfaceAlpha)) {
                    topTabs.items.forEachIndexed { i, (label, icon) ->
                        Tab(
                            selected = i == topTabs.selected,
                            onClick = { topTabs.onSelect(i) },
                            text = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                            icon = { Icon(icon, contentDescription = null) },
                        )
                    }
                }
            }
          }
        },
        floatingActionButton = floatingActionButton,
        content = content,
    )
}

/** A card in the app's card style (elevated, outlined, filled, glass or soft). */
@Composable
fun AppCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(AppTokens.CornerRadius)
    val base = modifier.fillMaxWidth()
    val clickable = if (onClick != null) base.clip(shape).clickable { onClick() } else base
    val inner: @Composable ColumnScope.() -> Unit = {
        Column(modifier = Modifier.padding(AppTokens.Spacing)) { content() }
    }
    when (AppTokens.CardStyle) {
        "outlined" -> OutlinedCard(
            modifier = clickable,
            shape = shape,
            border = BorderStroke(if (AppTokens.BorderWidth > 0.dp) AppTokens.BorderWidth else 1.dp, MaterialTheme.colorScheme.outlineVariant),
            content = inner,
        )
        "filled" -> Card(
            modifier = clickable,
            shape = shape,
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
            content = inner,
        )
        "glass" -> Card(
            modifier = clickable,
            shape = shape,
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface.copy(alpha = AppTokens.SurfaceAlpha)),
            border = BorderStroke(AppTokens.BorderWidth, MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f)),
            content = inner,
        )
        "soft" -> Card(
            modifier = clickable.shadow(AppTokens.CardElevation, shape, clip = false),
            shape = shape,
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.background),
            content = inner,
        )
        else -> ElevatedCard(
            modifier = clickable,
            shape = shape,
            elevation = CardDefaults.elevatedCardElevation(defaultElevation = AppTokens.CardElevation),
            content = inner,
        )
    }
}

/** A button in the app's button style. */
@Composable
fun AppButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
) {
    val shape = RoundedCornerShape(AppTokens.CornerRadius)
    val m = modifier.heightIn(min = AppTokens.ButtonHeight)
    val label: @Composable RowScope.() -> Unit = {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(text)
    }
    when (AppTokens.ButtonStyle) {
        "tonal" -> FilledTonalButton(onClick = onClick, modifier = m, enabled = enabled, shape = shape, content = label)
        "outlined" -> OutlinedButton(onClick = onClick, modifier = m, enabled = enabled, shape = shape, content = label)
        else -> Button(onClick = onClick, modifier = m, enabled = enabled, shape = shape, content = label)
    }
}

@Composable
fun SectionHeader(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = MaterialTheme.typography.titleMedium,
        color = MaterialTheme.colorScheme.primary,
        modifier = modifier.padding(top = AppTokens.Spacing, bottom = AppTokens.SpacingSmall),
    )
}

/** Shown when a list has no items yet. */
@Composable
fun EmptyState(title: String, message: String, icon: ImageVector, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.fillMaxWidth().padding(AppTokens.SpacingLarge * 2),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(icon, contentDescription = null, modifier = Modifier.size(56.dp), tint = MaterialTheme.colorScheme.primary.copy(alpha = 0.6f))
        Spacer(Modifier.height(AppTokens.Spacing))
        Text(title, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
        Spacer(Modifier.height(4.dp))
        Text(message, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
    }
}

/** A small card with a big number, e.g. "Tasks done: 12". */
@Composable
fun StatCard(label: String, value: String, modifier: Modifier = Modifier, icon: ImageVector? = null) {
    AppCard(modifier = modifier) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (icon != null) {
                Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
                Spacer(Modifier.width(8.dp))
            }
            Text(label, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.height(6.dp))
        Text(value, style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
    }
}

/** A simple bar chart drawn with Canvas (no chart library needed). */
@Composable
fun SimpleBarChart(
    values: List<Float>,
    labels: List<String>,
    modifier: Modifier = Modifier,
    barColor: Color = MaterialTheme.colorScheme.primary,
) {
    val max = (values.maxOrNull() ?: 0f).coerceAtLeast(1f)
    val track = MaterialTheme.colorScheme.surfaceVariant
    Column(modifier = modifier.fillMaxWidth()) {
        Canvas(modifier = Modifier.fillMaxWidth().height(140.dp)) {
            if (values.isEmpty()) return@Canvas
            val slot = size.width / values.size
            val barWidth = slot * 0.6f
            values.forEachIndexed { i, v ->
                val x = i * slot + (slot - barWidth) / 2f
                drawRoundRect(color = track, topLeft = Offset(x, 0f), size = Size(barWidth, size.height), cornerRadius = CornerRadius(8f, 8f))
                val h = size.height * (v / max)
                drawRoundRect(color = barColor, topLeft = Offset(x, size.height - h), size = Size(barWidth, h), cornerRadius = CornerRadius(8f, 8f))
            }
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            labels.forEach {
                Text(it, modifier = Modifier.weight(1f), style = MaterialTheme.typography.labelSmall, textAlign = TextAlign.Center, maxLines = 1)
            }
        }
    }
}

/** A labelled progress bar, progress from 0f to 1f. */
@Composable
fun ProgressRow(label: String, progress: Float, modifier: Modifier = Modifier) {
    Column(modifier = modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, style = MaterialTheme.typography.bodyMedium)
            Text("${(progress.coerceIn(0f, 1f) * 100).toInt()}%", style = MaterialTheme.typography.bodyMedium)
        }
        Spacer(Modifier.height(4.dp))
        LinearProgressIndicator(
            progress = { progress.coerceIn(0f, 1f) },
            modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)),
        )
    }
}

@Composable
fun SearchField(value: String, onValueChange: (String) -> Unit, placeholder: String, modifier: Modifier = Modifier) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth(),
        placeholder = { Text(placeholder) },
        leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null) },
        singleLine = true,
        shape = RoundedCornerShape(AppTokens.CornerRadius),
    )
}

/** A text field for numbers; returns the text so the caller decides how to parse it. */
@Composable
fun NumberField(value: String, onValueChange: (String) -> Unit, label: String, modifier: Modifier = Modifier, decimal: Boolean = false) {
    OutlinedTextField(
        value = value,
        onValueChange = { text -> onValueChange(text.filter { it.isDigit() || it == '-' || (decimal && (it == '.' || it == ',')) }) },
        label = { Text(label) },
        modifier = modifier.fillMaxWidth(),
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = if (decimal) KeyboardType.Decimal else KeyboardType.Number),
        shape = RoundedCornerShape(AppTokens.CornerRadius),
    )
}

/** Shows the system date picker; [onPicked] receives the chosen day as epoch millis. */
fun pickDate(context: Context, initial: Long, onPicked: (Long) -> Unit) {
    val c = Calendar.getInstance().apply { timeInMillis = initial }
    DatePickerDialog(
        context,
        { _, year, month, day ->
            val picked = Calendar.getInstance().apply {
                timeInMillis = initial
                set(year, month, day)
            }
            onPicked(picked.timeInMillis)
        },
        c.get(Calendar.YEAR),
        c.get(Calendar.MONTH),
        c.get(Calendar.DAY_OF_MONTH),
    ).show()
}

@Composable
fun ConfirmDialog(title: String, text: String, confirmLabel: String = "Delete", onConfirm: () -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = { TextButton(onClick = { onConfirm(); onDismiss() }) { Text(confirmLabel) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

/** One choice out of a few fixed options, shown as chips that scroll sideways. */
@Composable
fun ChoiceChips(label: String, options: List<String>, selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier = modifier.fillMaxWidth()) {
        if (label.isNotEmpty()) Text(label, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall),
        ) {
            options.forEach { o -> FilterChip(selected = selected == o, onClick = { onSelect(o) }, label = { Text(o) }) }
        }
    }
}

/**
 * Pick one item from a list, e.g. the project a time entry belongs to. [options] are (id, name) pairs;
 * id 0 means "none".
 */
@Composable
fun PickerField(label: String, options: List<Pair<Long, String>>, selected: Long, onSelect: (Long) -> Unit, modifier: Modifier = Modifier, noneLabel: String = "None") {
    var open by remember { mutableStateOf(false) }
    val current = options.firstOrNull { it.first == selected }?.second ?: noneLabel
    Box(modifier = modifier.fillMaxWidth()) {
        OutlinedButton(onClick = { open = true }, modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(AppTokens.CornerRadius)) {
            Text("$label: $current", modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Icon(Icons.Filled.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(text = { Text(noneLabel) }, onClick = { onSelect(0L); open = false })
            options.forEach { (id, name) ->
                DropdownMenuItem(text = { Text(name.ifBlank { "(untitled)" }) }, onClick = { onSelect(id); open = false })
            }
        }
    }
}

/** A compact "Sort: …" menu for lists. */
@Composable
fun SortMenu(options: List<String>, selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    Box(modifier = modifier) {
        TextButton(onClick = { open = true }) {
            Text("Sort: $selected", maxLines = 1)
            Icon(Icons.Filled.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            options.forEach { o -> DropdownMenuItem(text = { Text(o) }, onClick = { onSelect(o); open = false }) }
        }
    }
}
