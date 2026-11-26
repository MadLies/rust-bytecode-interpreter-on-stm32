import serial
import time

PORT = "/dev/ttyACM3"
BAUDRATE = 38400

ser = serial.Serial(PORT, BAUDRATE, timeout=0.1)

print(f"Listening on {PORT} at {BAUDRATE} baud...")

try:
    while True:
        data = ser.read(128)

        if data:
            try:
                print(data.decode("utf-8"), end="", flush=True)
            except UnicodeDecodeError:
                print(data, end="", flush=True)

        time.sleep(0.01)

except KeyboardInterrupt:
    print("\nClosing serial port...")

finally:
    ser.close()
