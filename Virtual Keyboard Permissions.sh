#!/bin/bash

# 1. Create the universal udev rule
# TAG+="uaccess" allows the current logged-in user access immediately
# GROUP="input" handles traditional permission schemes
echo 'KERNEL=="uinput", GROUP="input", MODE="0660", TAG+="uaccess", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/99-uinput.rules

# 2. Add the user to the input group (backup method for some older distros)
# Only runs if the group exists
if getent group input > /dev/null; then
    sudo usermod -a -G input $USER
fi

# 3. Apply the rules immediately to the system
sudo udevadm control --reload-rules
sudo udevadm trigger

echo "-------------------------------------------------------"
echo "✅ Setup Complete!"
echo "Your user '$(whoami)' now has permission to send keys."
echo "Note: If it doesn't work immediately, just log out and back in."
echo "-------------------------------------------------------"
