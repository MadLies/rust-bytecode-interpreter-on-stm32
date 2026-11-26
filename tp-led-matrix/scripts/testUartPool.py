import serial
import time
import sys

PORT = "/dev/ttyACM3"
BAUD = 38400

mode = "white"

if len(sys.argv) > 1:
    mode = sys.argv[1]

try:
    ser = serial.Serial(PORT, BAUD, timeout=1)
except Exception as e:
    print("Error opening serial port:", e)
    sys.exit(1)

print("Serial port opened:", PORT)
print("Mode:", mode)

time.sleep(2)

# ⭐ build RGB frame
def send_rgb_frame(r, g, b):
    pixel = bytes([r, g, b])
    payload = pixel * 64
    frame = bytes([0xff]) + payload
    ser.write(frame)

try:
    while True:

        if mode == "white":

            send_rgb_frame(255, 255, 255)
            print("Full white frame sent")
            time.sleep(1)

            send_rgb_frame(20, 20, 20)
            print("Dim gray frame sent")
            time.sleep(1)

        elif mode == "colors":

            send_rgb_frame(255, 255, 0)
            print("Yellow frame sent")
            time.sleep(1)

            send_rgb_frame(0, 0, 255)
            print("Blue frame sent")
            time.sleep(1)

            send_rgb_frame(255, 0, 0)
            print("Red frame sent")
            time.sleep(1)

        else:
            print("Unknown mode")
            break

except KeyboardInterrupt:
    print("\nStopped by user")

finally:
    ser.close()
    print("Serial port closed")
