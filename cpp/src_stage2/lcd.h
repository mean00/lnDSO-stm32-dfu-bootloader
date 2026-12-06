#pragma once

/**
 * @brief Initialize the ILI9341 display and draw the DFU USB logo.
 */
void lcdInit();

/**
 * @brief Advance and render the next DFU animation frame (anim_1..anim_23).
 */
void lcdNextAnimFrame();
