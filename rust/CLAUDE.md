This is the main directory of Rust embedded project.

The layout is as follows:

./crates/ - crates that can be developed independently to embedded code, and then can be imported in the embedded code.
./crates/display_menu - interaction with the menu display

./emb/demo/ - The final project with all the capabilities.

./emb/examples/ - working examples of various capabilities, tested with hardware. When adding code to demo, reuse those examples to implement particular functionalities!

./emb/examples/i2c_enumerate/ - interact with i2c
./emb/examples/blinky/ - blink led
./emb/examples/oled/ - interact with oled display
./emb/examples/encoder/ - handle rotational encoder with button
./emb/examples/pwn_sine/ - generate sine with pwm
./emb/examples/complementary_timer/ - set up complementary timer
./emb/examples/rtc/ - handle real time clock
./emb/examples/eeprom/ - handle eeprom

# development

Embedded code must run as no_std.

# deployment and testing

Do not deploy to the board on your own. I will do it myself, it requires special hardware interaction.
