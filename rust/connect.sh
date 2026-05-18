set -eux
openocd \
  -f interface/stlink.cfg \
  -c "transport select hla_swd" \
  -c "adapter speed 1000" \
  -f target/stm32f1x.cfg \
  -c "init"
#
# -c "reset_config srst_nogate connect_assert_srst" \
